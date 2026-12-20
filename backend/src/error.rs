//! API errors rendered exactly as specified in docs/api.md.

use std::collections::BTreeMap;

use axum::Json;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};

pub type Fields = BTreeMap<String, String>;
pub type AppResult<T> = Result<T, AppError>;

#[derive(Debug)]
pub enum AppError {
    BadRequest(String),
    Unauthenticated,
    Forbidden(String, Fields),
    Csrf,
    NotFound,
    /// Carries the current (masked) server record.
    VersionConflict(Box<Value>),
    Conflict(String),
    TooLarge,
    Validation(Fields),
    RateLimited(u64),
    Internal(String),
}

impl AppError {
    pub fn validation(field: &str, code: &str) -> Self {
        let mut f = Fields::new();
        f.insert(field.to_string(), code.to_string());
        AppError::Validation(f)
    }

    pub fn forbidden(msg: &str) -> Self {
        AppError::Forbidden(msg.to_string(), Fields::new())
    }

    pub fn bad_request(msg: impl Into<String>) -> Self {
        AppError::BadRequest(msg.into())
    }

    pub fn internal(err: impl std::fmt::Display) -> Self {
        AppError::Internal(err.to_string())
    }

    pub fn status(&self) -> StatusCode {
        match self {
            AppError::BadRequest(_) => StatusCode::BAD_REQUEST,
            AppError::Unauthenticated => StatusCode::UNAUTHORIZED,
            AppError::Forbidden(..) | AppError::Csrf => StatusCode::FORBIDDEN,
            AppError::NotFound => StatusCode::NOT_FOUND,
            AppError::VersionConflict(_) | AppError::Conflict(_) => StatusCode::CONFLICT,
            AppError::TooLarge => StatusCode::PAYLOAD_TOO_LARGE,
            AppError::Validation(_) => StatusCode::UNPROCESSABLE_ENTITY,
            AppError::RateLimited(_) => StatusCode::TOO_MANY_REQUESTS,
            AppError::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            AppError::BadRequest(_) => "bad_request",
            AppError::Unauthenticated => "unauthenticated",
            AppError::Forbidden(..) => "forbidden",
            AppError::Csrf => "csrf",
            AppError::NotFound => "not_found",
            AppError::VersionConflict(_) => "version_conflict",
            AppError::Conflict(_) => "conflict",
            AppError::TooLarge => "too_large",
            AppError::Validation(_) => "validation",
            AppError::RateLimited(_) => "rate_limited",
            AppError::Internal(_) => "internal",
        }
    }

    pub fn message(&self) -> String {
        match self {
            AppError::BadRequest(m) | AppError::Conflict(m) => m.clone(),
            AppError::Forbidden(m, _) => m.clone(),
            AppError::Unauthenticated => "Authentication required".into(),
            AppError::Csrf => "CSRF token missing or invalid".into(),
            AppError::NotFound => "Not found".into(),
            AppError::VersionConflict(_) => "The record was changed by someone else".into(),
            AppError::TooLarge => "Payload too large".into(),
            AppError::Validation(_) => "Validation failed".into(),
            AppError::RateLimited(_) => "Too many failed attempts, try again later".into(),
            AppError::Internal(_) => "Internal server error".into(),
        }
    }

    /// JSON body as documented; also used for `rejected` sync results.
    pub fn body(&self) -> Value {
        let mut v = json!({ "error": self.code(), "message": self.message() });
        let obj = v.as_object_mut().expect("object");
        match self {
            AppError::Validation(f) => {
                obj.insert("fields".into(), json!(f));
            }
            AppError::Forbidden(_, f) if !f.is_empty() => {
                obj.insert("fields".into(), json!(f));
            }
            AppError::VersionConflict(rec) => {
                obj.insert("record".into(), (**rec).clone());
            }
            _ => {}
        }
        v
    }
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code(), self.message())
    }
}

impl std::error::Error for AppError {}

impl From<sqlx::Error> for AppError {
    fn from(e: sqlx::Error) -> Self {
        AppError::Internal(format!("database error: {e}"))
    }
}

impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        AppError::Internal(format!("io error: {e}"))
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        if let AppError::Internal(detail) = &self {
            // Detail never contains request bodies; it is a library error message.
            tracing::error!(error = %detail, "internal error");
        }
        let status = self.status();
        let mut resp = (status, Json(self.body())).into_response();
        if let AppError::RateLimited(secs) = &self
            && let Ok(v) = HeaderValue::from_str(&secs.to_string())
        {
            resp.headers_mut().insert(header::RETRY_AFTER, v);
        }
        resp
    }
}
