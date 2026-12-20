//! Health, setup, login/logout, profile and password change.

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::http::header::SET_COOKIE;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::Row;

use super::extract::AppJson;
use crate::auth::password::{hash_async, validate_password, verify_async};
use crate::auth::{ClientIp, CurrentUser, clear_cookie, create_session, session_cookie};
use crate::db::{begin_write, setting};
use crate::error::{AppError, AppResult};
use crate::state::AppState;
use crate::util::{ct_eq, new_id, now_ts};

pub const LOCALES: &[&str] = &["cs", "en"];

pub async fn health(State(state): State<AppState>) -> AppResult<Json<Value>> {
    sqlx::query("SELECT 1").execute(&state.pool).await?;
    Ok(Json(
        json!({ "status": "ok", "version": env!("CARGO_PKG_VERSION") }),
    ))
}

async fn user_count(state: &AppState) -> AppResult<i64> {
    Ok(sqlx::query_scalar("SELECT COUNT(*) FROM users")
        .fetch_one(&state.pool)
        .await?)
}

pub async fn setup_status(State(state): State<AppState>) -> AppResult<Json<Value>> {
    Ok(Json(json!({
        "needs_setup": user_count(&state).await? == 0,
        "token_required": state.config.setup_token.is_some(),
    })))
}

pub fn validate_username(username: &str) -> AppResult<()> {
    let n = username.chars().count();
    if !(3..=32).contains(&n)
        || !username
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    {
        return Err(AppError::validation("username", "invalid"));
    }
    Ok(())
}

pub fn validate_display_name(name: &str) -> AppResult<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(AppError::validation("display_name", "required"));
    }
    if name.chars().count() > 200 {
        return Err(AppError::validation("display_name", "too_long"));
    }
    Ok(name.to_string())
}

pub fn validate_locale(locale: &str) -> AppResult<()> {
    if LOCALES.contains(&locale) {
        Ok(())
    } else {
        Err(AppError::validation("locale", "invalid"))
    }
}

#[derive(Deserialize)]
pub struct SetupBody {
    username: String,
    display_name: String,
    password: String,
    locale: Option<String>,
    setup_token: Option<String>,
}

fn auth_response(
    state: &AppState,
    user: &CurrentUser,
    token: &str,
    status: StatusCode,
) -> Response {
    let mut resp = (
        status,
        Json(json!({ "user": user.to_json(), "csrf_token": user.csrf_token })),
    )
        .into_response();
    resp.headers_mut()
        .insert(SET_COOKIE, session_cookie(state, token));
    resp
}

pub async fn setup(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    AppJson(body): AppJson<SetupBody>,
) -> AppResult<Response> {
    if let Some(expected) = &state.config.setup_token {
        if let Some(wait) = state.limiter.check(&ip, "setup") {
            return Err(AppError::RateLimited(wait));
        }
        let given = body.setup_token.as_deref().unwrap_or_default();
        if !ct_eq(given.as_bytes(), expected.as_bytes()) {
            state.limiter.record_failure(&ip, "setup");
            return Err(AppError::forbidden("Invalid setup token"));
        }
    }
    validate_username(&body.username)?;
    let display_name = validate_display_name(&body.display_name)?;
    validate_password("password", &body.password)?;
    let locale = match body.locale {
        Some(l) => {
            validate_locale(&l)?;
            l
        }
        None => "cs".to_string(),
    };
    let hash = hash_async(body.password).await?;
    let mut tx = begin_write(&state.pool).await?;
    if sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM users")
        .fetch_one(&mut *tx)
        .await?
        > 0
    {
        return Err(AppError::Conflict(
            "Setup has already been completed".into(),
        ));
    }
    let id = new_id();
    let now = now_ts();
    sqlx::query("INSERT INTO users (id, username, display_name, password_hash, role, locale, disabled, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, 'admin', ?5, 0, ?6, ?6)")
        .bind(&id)
        .bind(&body.username)
        .bind(&display_name)
        .bind(&hash)
        .bind(&locale)
        .bind(&now)
        .execute(&mut *tx)
        .await?;
    let (token, csrf) = create_session(&mut tx, &state, &id).await?;
    tx.commit().await?;
    let user = CurrentUser {
        id,
        username: body.username,
        display_name,
        role: "admin".into(),
        person_id: None,
        locale,
        disabled: false,
        created_at: now,
        token_hash: String::new(),
        csrf_token: csrf,
    };
    Ok(auth_response(&state, &user, &token, StatusCode::OK))
}

#[derive(Deserialize)]
pub struct LoginBody {
    username: String,
    password: String,
}

pub async fn login(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    AppJson(body): AppJson<LoginBody>,
) -> AppResult<Response> {
    if let Some(wait) = state.limiter.check(&ip, &body.username) {
        return Err(AppError::RateLimited(wait));
    }
    let row = sqlx::query("SELECT id, username, display_name, password_hash, role, person_id, locale, disabled, created_at FROM users WHERE username = ?1")
        .bind(body.username.trim())
        .fetch_optional(&state.pool)
        .await?;
    // Always verify against *some* hash so unknown users cost the same time as wrong passwords.
    let (hash, user_row) = match &row {
        Some(r) => (r.get::<String, _>("password_hash"), Some(r)),
        None => (state.dummy_hash.as_ref().clone(), None),
    };
    let ok = verify_async(body.password, hash).await?;
    let Some(r) = user_row.filter(|r| ok && r.get::<i64, _>("disabled") == 0) else {
        state.limiter.record_failure(&ip, &body.username);
        return Err(AppError::Unauthenticated);
    };
    state.limiter.record_success(&ip, &body.username);
    let id: String = r.get("id");
    let mut conn = state.pool.acquire().await?;
    let (token, csrf) = create_session(&mut conn, &state, &id).await?;
    let user = CurrentUser {
        id,
        username: r.get("username"),
        display_name: r.get("display_name"),
        role: r.get("role"),
        person_id: r.get("person_id"),
        locale: r.get("locale"),
        disabled: false,
        created_at: r.get("created_at"),
        token_hash: String::new(),
        csrf_token: csrf,
    };
    Ok(auth_response(&state, &user, &token, StatusCode::OK))
}

pub async fn logout(State(state): State<AppState>, user: CurrentUser) -> AppResult<Response> {
    sqlx::query("DELETE FROM sessions WHERE token_hash = ?1")
        .bind(&user.token_hash)
        .execute(&state.pool)
        .await?;
    let mut resp = StatusCode::NO_CONTENT.into_response();
    resp.headers_mut().insert(SET_COOKIE, clear_cookie(&state));
    Ok(resp)
}

pub async fn me(user: CurrentUser) -> Json<Value> {
    Json(json!({ "user": user.to_json(), "csrf_token": user.csrf_token }))
}

#[derive(Deserialize)]
pub struct PasswordBody {
    current_password: String,
    new_password: String,
}

pub async fn change_password(
    State(state): State<AppState>,
    user: CurrentUser,
    AppJson(body): AppJson<PasswordBody>,
) -> AppResult<StatusCode> {
    validate_password("new_password", &body.new_password)?;
    let hash: String = sqlx::query_scalar("SELECT password_hash FROM users WHERE id = ?1")
        .bind(&user.id)
        .fetch_one(&state.pool)
        .await?;
    if !verify_async(body.current_password, hash).await? {
        return Err(AppError::validation("current_password", "invalid"));
    }
    let new_hash = hash_async(body.new_password).await?;
    let mut tx = begin_write(&state.pool).await?;
    sqlx::query("UPDATE users SET password_hash = ?1, updated_at = ?2 WHERE id = ?3")
        .bind(&new_hash)
        .bind(now_ts())
        .bind(&user.id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM sessions WHERE user_id = ?1 AND token_hash != ?2")
        .bind(&user.id)
        .bind(&user.token_hash)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn patch_me(
    State(state): State<AppState>,
    user: CurrentUser,
    AppJson(body): AppJson<serde_json::Map<String, Value>>,
) -> AppResult<Json<Value>> {
    let mut display_name = None;
    let mut locale = None;
    let mut fields = crate::error::Fields::new();
    for (k, v) in &body {
        match k.as_str() {
            "display_name" => match v.as_str().map(validate_display_name) {
                Some(Ok(n)) => display_name = Some(n),
                Some(Err(_)) => {
                    fields.insert(k.clone(), "invalid".into());
                }
                None => {
                    fields.insert(k.clone(), "invalid".into());
                }
            },
            "locale" => match v.as_str().filter(|l| LOCALES.contains(l)) {
                Some(l) => locale = Some(l.to_string()),
                None => {
                    fields.insert(k.clone(), "invalid".into());
                }
            },
            _ => {
                fields.insert(k.clone(), "forbidden_field".into());
            }
        }
    }
    if !fields.is_empty() {
        return Err(AppError::Validation(fields));
    }
    let mut updated = user.clone();
    if let Some(n) = display_name {
        updated.display_name = n;
    }
    if let Some(l) = locale {
        updated.locale = l;
    }
    sqlx::query("UPDATE users SET display_name = ?1, locale = ?2, updated_at = ?3 WHERE id = ?4")
        .bind(&updated.display_name)
        .bind(&updated.locale)
        .bind(now_ts())
        .bind(&user.id)
        .execute(&state.pool)
        .await?;
    Ok(Json(updated.to_json()))
}

/// Default locale from settings (used when creating users without an explicit locale).
pub async fn default_locale(conn: &mut sqlx::SqliteConnection) -> AppResult<String> {
    Ok(setting(conn, "default_locale")
        .await?
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_else(|| "cs".into()))
}
