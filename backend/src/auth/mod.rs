//! Authentication: sessions, CSRF, origin check, current-user extractor, client IP.

pub mod password;
pub mod ratelimit;

use std::net::SocketAddr;

use axum::extract::{ConnectInfo, FromRequestParts, Request, State};
use axum::http::header::{COOKIE, HOST, ORIGIN, SET_COOKIE};
use axum::http::request::Parts;
use axum::http::{HeaderMap, HeaderValue, Method};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};
use sqlx::{Row, SqliteConnection};

use crate::error::{AppError, AppResult};
use crate::state::AppState;
use crate::util::{ct_eq, now_ts, random_token, sha256_hex, ts_offset_secs};

pub const COOKIE_NAME: &str = "gk_session";
pub const CSRF_HEADER: &str = "x-csrf-token";
/// `last_seen_at`/`expires_at` are refreshed at most this often (seconds).
const REFRESH_INTERVAL_SECS: i64 = 5 * 60;

#[derive(Clone, Debug)]
pub struct CurrentUser {
    pub id: String,
    pub username: String,
    pub display_name: String,
    pub role: String,
    pub person_id: Option<String>,
    pub locale: String,
    pub disabled: bool,
    pub created_at: String,
    pub token_hash: String,
    pub csrf_token: String,
}

impl CurrentUser {
    pub fn is_admin(&self) -> bool {
        self.role == "admin"
    }

    pub fn require_admin(&self) -> AppResult<()> {
        if self.is_admin() {
            Ok(())
        } else {
            Err(AppError::forbidden("Administrator role required"))
        }
    }

    pub fn to_json(&self) -> Value {
        json!({
            "id": self.id, "username": self.username, "display_name": self.display_name,
            "role": self.role, "person_id": self.person_id, "locale": self.locale,
            "disabled": self.disabled, "created_at": self.created_at,
        })
    }
}

impl<S: Send + Sync> FromRequestParts<S> for CurrentUser {
    type Rejection = AppError;
    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Self::Rejection> {
        parts
            .extensions
            .get::<CurrentUser>()
            .cloned()
            .ok_or(AppError::Unauthenticated)
    }
}

/// Client IP: socket address, or the right-most `X-Forwarded-For` entry when proxies are trusted.
pub struct ClientIp(pub String);

impl FromRequestParts<AppState> for ClientIp {
    type Rejection = AppError;
    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        if state.config.trust_proxy
            && let Some(xff) = parts
                .headers
                .get("x-forwarded-for")
                .and_then(|v| v.to_str().ok())
            && let Some(last) = xff.rsplit(',').map(str::trim).find(|s| !s.is_empty())
        {
            return Ok(ClientIp(last.chars().take(64).collect()));
        }
        let ip = parts
            .extensions
            .get::<ConnectInfo<SocketAddr>>()
            .map_or_else(|| "unknown".to_string(), |c| c.0.ip().to_string());
        Ok(ClientIp(ip))
    }
}

pub fn session_cookie(state: &AppState, token: &str) -> HeaderValue {
    let max_age = state.config.session_ttl_days * 86_400;
    let secure = if state.config.cookie_secure {
        "; Secure"
    } else {
        ""
    };
    HeaderValue::from_str(&format!(
        "{COOKIE_NAME}={token}; HttpOnly; SameSite=Lax; Path=/; Max-Age={max_age}{secure}"
    ))
    .expect("cookie header is ASCII")
}

pub fn clear_cookie(state: &AppState) -> HeaderValue {
    let secure = if state.config.cookie_secure {
        "; Secure"
    } else {
        ""
    };
    HeaderValue::from_str(&format!(
        "{COOKIE_NAME}=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0{secure}"
    ))
    .expect("cookie header is ASCII")
}

fn cookie_token(headers: &HeaderMap) -> Option<String> {
    headers
        .get_all(COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|kv| kv.trim().split_once('='))
        .find(|(k, _)| *k == COOKIE_NAME)
        .map(|(_, v)| v.to_string())
        .filter(|v| !v.is_empty())
}

/// Creates a session; returns (token, csrf_token).
pub async fn create_session(
    conn: &mut SqliteConnection,
    state: &AppState,
    user_id: &str,
) -> AppResult<(String, String)> {
    let token = random_token();
    let csrf = random_token();
    let now = now_ts();
    sqlx::query("INSERT INTO sessions (token_hash, user_id, csrf_token, created_at, last_seen_at, expires_at) VALUES (?1, ?2, ?3, ?4, ?4, ?5)")
        .bind(sha256_hex(&token))
        .bind(user_id)
        .bind(&csrf)
        .bind(&now)
        .bind(ts_offset_secs(state.config.session_ttl_days * 86_400))
        .execute(conn)
        .await?;
    Ok((token, csrf))
}

fn is_unsafe(m: &Method) -> bool {
    !matches!(*m, Method::GET | Method::HEAD | Method::OPTIONS)
}

/// Paths that need no CSRF token (nobody is logged in yet).
fn csrf_exempt(path: &str) -> bool {
    path == "/api/setup" || path == "/api/auth/login"
}

fn origin_ok(state: &AppState, headers: &HeaderMap) -> bool {
    let Some(origin) = headers.get(ORIGIN) else {
        return true;
    };
    let Ok(origin) = origin.to_str() else {
        return false;
    };
    let origin = origin.trim_end_matches('/');
    if let Some(public) = &state.config.public_url
        && origin.eq_ignore_ascii_case(public)
    {
        return true;
    }
    let authority = origin.split_once("://").map(|(_, a)| a);
    let mut hosts: Vec<&str> = Vec::new();
    if let Some(h) = headers.get(HOST).and_then(|v| v.to_str().ok()) {
        hosts.push(h);
    }
    if state.config.trust_proxy
        && let Some(h) = headers
            .get("x-forwarded-host")
            .and_then(|v| v.to_str().ok())
    {
        hosts.push(h.rsplit(',').next().unwrap_or(h).trim());
    }
    authority.is_some_and(|a| hosts.iter().any(|h| h.eq_ignore_ascii_case(a)))
}

/// Resolves the session, enforces origin + CSRF on state-changing requests and slides expiry.
pub async fn middleware(State(state): State<AppState>, mut req: Request, next: Next) -> Response {
    let unsafe_method = is_unsafe(req.method());
    if unsafe_method && !origin_ok(&state, req.headers()) {
        return AppError::Csrf.into_response();
    }
    let mut refreshed_token: Option<String> = None;
    if let Some(token) = cookie_token(req.headers()) {
        match load_session(&state, &token).await {
            Ok(Some(user)) => {
                if unsafe_method && !csrf_exempt(req.uri().path()) {
                    let sent = req
                        .headers()
                        .get(CSRF_HEADER)
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or_default();
                    if !ct_eq(sent.as_bytes(), user.csrf_token.as_bytes()) {
                        return AppError::Csrf.into_response();
                    }
                }
                if let Ok(true) = slide_session(&state, &user).await {
                    refreshed_token = Some(token);
                }
                req.extensions_mut().insert(user);
            }
            Ok(None) => {}
            Err(e) => return e.into_response(),
        }
    }
    let mut resp = next.run(req).await;
    if let Some(token) = refreshed_token
        && !resp.headers().contains_key(SET_COOKIE)
    {
        resp.headers_mut()
            .append(SET_COOKIE, session_cookie(&state, &token));
    }
    resp
}

async fn load_session(state: &AppState, token: &str) -> AppResult<Option<CurrentUser>> {
    let row = sqlx::query(
        "SELECT s.token_hash, s.csrf_token, u.id, u.username, u.display_name, u.role, u.person_id, u.locale, u.disabled, u.created_at \
         FROM sessions s JOIN users u ON u.id = s.user_id \
         WHERE s.token_hash = ?1 AND s.expires_at > ?2 AND u.disabled = 0",
    )
    .bind(sha256_hex(token))
    .bind(now_ts())
    .fetch_optional(&state.pool)
    .await?;
    Ok(row.map(|r| CurrentUser {
        id: r.get("id"),
        username: r.get("username"),
        display_name: r.get("display_name"),
        role: r.get("role"),
        person_id: r.get("person_id"),
        locale: r.get("locale"),
        disabled: r.get::<i64, _>("disabled") != 0,
        created_at: r.get("created_at"),
        token_hash: r.get("token_hash"),
        csrf_token: r.get("csrf_token"),
    }))
}

/// Sliding expiration; returns whether the session was extended (cookie must be re-sent).
async fn slide_session(state: &AppState, user: &CurrentUser) -> AppResult<bool> {
    let threshold = ts_offset_secs(-REFRESH_INTERVAL_SECS);
    let res = sqlx::query("UPDATE sessions SET last_seen_at = ?1, expires_at = ?2 WHERE token_hash = ?3 AND last_seen_at < ?4")
        .bind(now_ts())
        .bind(ts_offset_secs(state.config.session_ttl_days * 86_400))
        .bind(&user.token_hash)
        .bind(threshold)
        .execute(&state.pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

/// Background maintenance: expired sessions, old sync ops, stale limiter entries.
pub async fn purge_expired(state: &AppState) -> AppResult<()> {
    sqlx::query("DELETE FROM sessions WHERE expires_at <= ?1")
        .bind(now_ts())
        .execute(&state.pool)
        .await?;
    sqlx::query("DELETE FROM sync_ops WHERE created_at < ?1")
        .bind(ts_offset_secs(-30 * 86_400))
        .execute(&state.pool)
        .await?;
    state.limiter.purge();
    Ok(())
}
