//! HTTP handlers and the API router.

pub mod admin;
pub mod auth;
pub mod entities;
pub mod export;
pub mod extract;
pub mod photos;
pub mod read;
pub mod settings;
pub mod sync;
pub mod users;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::routing::{get, patch, post, put};

use crate::state::AppState;

const JSON_LIMIT: usize = 1024 * 1024;
const BULK_LIMIT: usize = 32 * 1024 * 1024;

/// All `/api/*` routes (full paths), without the auth middleware.
pub fn routes(state: &AppState) -> Router<AppState> {
    let upload_limit = state.config.max_upload_bytes() + 64 * 1024;
    let small = Router::new()
        .route("/api/health", get(auth::health))
        .route("/api/setup", get(auth::setup_status).post(auth::setup))
        .route("/api/auth/login", post(auth::login))
        .route("/api/auth/logout", post(auth::logout))
        .route("/api/auth/me", get(auth::me))
        .route("/api/auth/password", post(auth::change_password))
        .route("/api/me", patch(auth::patch_me))
        .route("/api/users", get(users::list).post(users::create))
        .route(
            "/api/users/{id}",
            patch(users::update).delete(users::delete),
        )
        .route("/api/settings", get(settings::get).patch(settings::patch))
        .route("/api/year-budgets", get(settings::year_budgets))
        .route(
            "/api/year-budgets/{year}",
            put(settings::put_year_budget).delete(settings::delete_year_budget),
        )
        .route("/api/event-templates", get(settings::event_templates))
        .route("/api/dashboard", get(read::dashboard))
        .route("/api/seasons/{id}/overview", get(read::season_overview))
        .route("/api/people/{id}/summary", get(read::person_summary))
        .route("/api/stats", get(read::stats))
        .route("/api/budgets", get(read::budgets))
        .route("/api/photos/{id}", get(photos::download))
        .route("/api/sync/pull", get(sync::pull))
        .route("/api/export/gifts.csv", get(export::gifts_csv))
        .route("/api/export/data.json", get(export::data_json))
        .route("/api/admin/backup", get(admin::backup))
        .merge(entities::routes())
        .layer(DefaultBodyLimit::max(JSON_LIMIT));
    let bulk = Router::new()
        .route("/api/sync/push", post(sync::push))
        .route("/api/import/data.json", post(export::import_json))
        .layer(DefaultBodyLimit::max(BULK_LIMIT));
    let photos = Router::new()
        .route("/api/photos", post(photos::upload))
        .layer(DefaultBodyLimit::max(upload_limit));
    let restore = Router::new()
        .route("/api/admin/restore", post(admin::restore))
        .layer(DefaultBodyLimit::max(admin::MAX_RESTORE_BYTES as usize));
    small.merge(bulk).merge(photos).merge(restore)
}
