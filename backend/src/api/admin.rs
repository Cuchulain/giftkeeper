//! Admin: backup download and staged restore.

use axum::body::Body;
use axum::extract::{Multipart, State};
use axum::http::header::{CONTENT_DISPOSITION, CONTENT_TYPE};
use axum::http::{HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};
use tokio::io::AsyncWriteExt;
use tokio_util::io::ReaderStream;

use crate::auth::CurrentUser;
use crate::backup;
use crate::error::{AppError, AppResult};
use crate::state::AppState;
use crate::util::new_id;

pub const MAX_RESTORE_BYTES: u64 = 8 * 1024 * 1024 * 1024;

pub async fn backup(State(state): State<AppState>, admin: CurrentUser) -> AppResult<Response> {
    admin.require_admin()?;
    let out = state
        .config
        .data_dir
        .join(format!("backup-download-{}.tar.gz", new_id()));
    backup::create_backup(&state.pool, &state.config, &out)
        .await
        .map_err(AppError::Internal)?;
    let file = tokio::fs::File::open(&out).await?;
    // The open handle keeps the data readable; the directory entry is no longer needed.
    let _ = tokio::fs::remove_file(&out).await;
    let name = format!(
        "giftkeeper-backup-{}.tar.gz",
        crate::util::now_ts().replace([':', '.'], "-")
    );
    let mut resp = Body::from_stream(ReaderStream::new(file)).into_response();
    let h = resp.headers_mut();
    h.insert(CONTENT_TYPE, HeaderValue::from_static("application/gzip"));
    h.insert(
        CONTENT_DISPOSITION,
        HeaderValue::from_str(&format!("attachment; filename=\"{name}\"")).expect("ascii header"),
    );
    Ok(resp)
}

pub async fn restore(
    State(state): State<AppState>,
    admin: CurrentUser,
    mut multipart: Multipart,
) -> AppResult<(StatusCode, axum::Json<Value>)> {
    admin.require_admin()?;
    let tmp = state
        .config
        .restore_dir()
        .join(format!("upload-{}.tmp", new_id()));
    let result = async {
        let mut received = false;
        while let Some(mut field) = multipart.next_field().await.map_err(map_multipart)? {
            if field.name() != Some("file") {
                continue;
            }
            let mut file = tokio::fs::File::create(&tmp).await?;
            let mut size: u64 = 0;
            while let Some(chunk) = field.chunk().await.map_err(map_multipart)? {
                size += chunk.len() as u64;
                if size > MAX_RESTORE_BYTES {
                    return Err(AppError::TooLarge);
                }
                file.write_all(&chunk).await?;
            }
            file.flush().await?;
            received = true;
            break;
        }
        if !received {
            return Err(AppError::validation("file", "required"));
        }
        backup::stage_restore(&state.config, &tmp)
            .await
            .map_err(|e| AppError::BadRequest(format!("Invalid backup archive: {e}")))
    }
    .await;
    if result.is_err() {
        let _ = tokio::fs::remove_file(&tmp).await;
    }
    result?;
    Ok((StatusCode::ACCEPTED, axum::Json(json!({ "staged": true }))))
}

fn map_multipart(e: axum::extract::multipart::MultipartError) -> AppError {
    if e.status() == StatusCode::PAYLOAD_TOO_LARGE {
        AppError::TooLarge
    } else {
        AppError::BadRequest("Malformed multipart body".into())
    }
}
