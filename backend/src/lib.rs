//! GiftKeeper backend: REST API, sync, static file serving.

pub mod api;
pub mod auth;
pub mod backup;
pub mod cli;
pub mod config;
pub mod cursor;
pub mod db;
pub mod entities;
pub mod error;
pub mod giftquery;
pub mod money;
pub mod photos;
pub mod privacy;
pub mod readmodels;
pub mod solstice;
pub mod state;
pub mod sync;
pub mod util;

use std::net::SocketAddr;
use std::time::Duration;

use axum::Router;
use axum::extract::Request;
use axum::http::header::{CACHE_CONTROL, HeaderName};
use axum::http::{HeaderValue, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use serde_json::json;
use tower::ServiceExt;
use tower_http::compression::CompressionLayer;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::trace::{DefaultOnResponse, TraceLayer};
use tracing::Level;

pub use config::Config;
pub use state::AppState;

use crate::error::AppError;

const CSP: &str = "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; connect-src 'self'; font-src 'self'; manifest-src 'self'; worker-src 'self'; object-src 'none'; base-uri 'self'; form-action 'self'; frame-ancestors 'none'";

fn is_api_path(path: &str) -> bool {
    path == "/api" || path.starts_with("/api/")
}

/// Security headers on every response and the cache rules of the shared contract.
async fn finalize(req: Request, next: Next) -> Response {
    let path = req.uri().path().to_string();
    let mut resp = next.run(req).await;
    let ok = resp.status().is_success();
    let h = resp.headers_mut();
    for (name, value) in [
        ("content-security-policy", CSP),
        ("x-content-type-options", "nosniff"),
        ("x-frame-options", "DENY"),
        ("referrer-policy", "same-origin"),
        (
            "permissions-policy",
            "camera=(), microphone=(), geolocation=()",
        ),
    ] {
        h.insert(
            HeaderName::from_static(name),
            HeaderValue::from_static(value),
        );
    }
    if is_api_path(&path) {
        if !h.contains_key(CACHE_CONTROL) {
            h.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
        }
    } else if path.starts_with("/assets/") && ok {
        h.insert(
            CACHE_CONTROL,
            HeaderValue::from_static("public, max-age=31536000, immutable"),
        );
    } else {
        // index.html, sw.js, registerSW.js, manifest.webmanifest, SPA fallback, icons: always revalidate.
        h.insert(CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    }
    resp
}

async fn method_not_allowed() -> Response {
    (
        StatusCode::METHOD_NOT_ALLOWED,
        axum::Json(json!({ "error": "bad_request", "message": "Method not allowed" })),
    )
        .into_response()
}

/// The full application router (API + static files + SPA fallback).
pub fn build_app(state: AppState) -> Router {
    let static_dir = state.config.static_dir.clone();
    let index = static_dir.join("index.html");
    let spa = ServeDir::new(&static_dir)
        .append_index_html_on_directories(true)
        .fallback(ServeFile::new(index));
    let plain = ServeDir::new(&static_dir).append_index_html_on_directories(true);

    let api = api::routes(&state).layer(middleware::from_fn_with_state(
        state.clone(),
        auth::middleware,
    ));
    Router::new()
        .merge(api)
        .method_not_allowed_fallback(method_not_allowed)
        .fallback(move |req: Request| {
            let (spa, plain) = (spa.clone(), plain.clone());
            async move {
                let path = req.uri().path().to_string();
                if is_api_path(&path) {
                    return AppError::NotFound.into_response();
                }
                // Missing assets and files with an extension are real 404s; extension-less paths are SPA routes.
                let last = path.rsplit('/').next().unwrap_or_default();
                let result = if path.starts_with("/assets/") || last.contains('.') { plain.oneshot(req).await.map(IntoResponse::into_response) } else { spa.oneshot(req).await.map(IntoResponse::into_response) };
                result.unwrap_or_else(|never| match never {})
            }
        })
        .with_state(state)
        .layer(middleware::from_fn(finalize))
        .layer(CompressionLayer::new())
        .layer(
            TraceLayer::new_for_http()
                // Method and path only: never the query string, headers (cookies) or bodies.
                .make_span_with(|req: &Request| tracing::info_span!("http", method = %req.method(), path = %req.uri().path()))
                .on_response(DefaultOnResponse::new().level(Level::INFO)),
        )
}

/// Hourly housekeeping: expired sessions, old sync ops, limiter entries.
pub fn spawn_maintenance(state: AppState) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(3600));
        loop {
            tick.tick().await;
            if let Err(e) = auth::purge_expired(&state).await {
                tracing::warn!(error = %e, "maintenance failed");
            }
        }
    })
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let term = async {
        if let Ok(mut s) = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            s.recv().await;
        }
    };
    #[cfg(not(unix))]
    let term = std::future::pending::<()>();
    tokio::select! {
        () = ctrl_c => {},
        () = term => {},
    }
}

/// Runs the server until SIGTERM/SIGINT, then closes the pool (WAL checkpoint).
pub async fn run_server(config: Config) -> Result<(), String> {
    let pool = db::open(&config).await?;
    let state = AppState::new(pool.clone(), config.clone());
    let maintenance = spawn_maintenance(state.clone());
    let listener = tokio::net::TcpListener::bind(&config.bind)
        .await
        .map_err(|e| format!("cannot bind {}: {e}", config.bind))?;
    tracing::info!(bind = %config.bind, "giftkeeper listening");
    let app = build_app(state).into_make_service_with_connect_info::<SocketAddr>();
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .map_err(|e| format!("server error: {e}"))?;
    tracing::info!("shutting down");
    maintenance.abort();
    pool.close().await;
    Ok(())
}
