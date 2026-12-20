//! Photo upload and access-controlled download.

use axum::Json;
use axum::extract::{Multipart, Path, State};
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE, HeaderName};
use axum::http::{HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};
use sqlx::SqliteConnection;

use super::extract::AppQuery;
use crate::auth::CurrentUser;
use crate::db::begin_write;
use crate::error::{AppError, AppResult};
use crate::photos;
use crate::privacy;
use crate::state::AppState;
use crate::util::{is_uuid, new_id, now_ts};

pub async fn upload(
    State(state): State<AppState>,
    user: CurrentUser,
    mut multipart: Multipart,
) -> AppResult<(StatusCode, Json<Value>)> {
    let limit = state.config.max_upload_bytes();
    let mut data: Option<Vec<u8>> = None;
    while let Some(mut field) = multipart.next_field().await.map_err(multipart_err)? {
        if field.name() != Some("file") {
            continue;
        }
        let mut buf: Vec<u8> = Vec::new();
        while let Some(chunk) = field.chunk().await.map_err(multipart_err)? {
            if buf.len() + chunk.len() > limit {
                return Err(AppError::TooLarge);
            }
            buf.extend_from_slice(&chunk);
        }
        data = Some(buf);
        break;
    }
    let data = data.ok_or_else(|| AppError::validation("file", "required"))?;
    let processed = tokio::task::spawn_blocking(move || photos::process(&data))
        .await
        .map_err(AppError::internal)??;
    let id = new_id();
    photos::store(&state.config, &id, &processed).await?;
    let res = async {
        let mut tx = begin_write(&state.pool).await?;
        sqlx::query("INSERT INTO photos (id, owner_id, content_type, width, height, byte_size, created_at) VALUES (?1, ?2, 'image/jpeg', ?3, ?4, ?5, ?6)")
            .bind(&id)
            .bind(&user.id)
            .bind(i64::from(processed.width))
            .bind(i64::from(processed.height))
            .bind(processed.full.len() as i64)
            .bind(now_ts())
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok::<_, AppError>(())
    }
    .await;
    if let Err(e) = res {
        photos::remove_files(&state.config, &id).await;
        return Err(e);
    }
    Ok((
        StatusCode::CREATED,
        Json(json!({ "id": id, "width": processed.width, "height": processed.height })),
    ))
}

fn multipart_err(e: axum::extract::multipart::MultipartError) -> AppError {
    if e.status() == StatusCode::PAYLOAD_TOO_LARGE {
        AppError::TooLarge
    } else {
        AppError::BadRequest("Malformed multipart body".into())
    }
}

#[derive(serde::Deserialize)]
pub struct SizeQuery {
    size: Option<String>,
}

/// Access rules (docs/api.md): used by a person → any user; used by a gift → only when that
/// gift is visible; unreferenced → uploader only.
async fn can_view(
    conn: &mut SqliteConnection,
    user: &CurrentUser,
    photo_id: &str,
    owner_id: &str,
) -> AppResult<bool> {
    if sqlx::query("SELECT 1 FROM people WHERE photo_id = ?1 AND deleted_at IS NULL")
        .bind(photo_id)
        .fetch_optional(&mut *conn)
        .await?
        .is_some()
    {
        return Ok(true);
    }
    let sql = privacy::with_visible("SELECT 1 FROM visible_gifts WHERE photo_id = ?3");
    let visible = sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(&user.id)
        .bind(&user.person_id)
        .bind(photo_id)
        .fetch_optional(&mut *conn)
        .await?;
    if visible.is_some() {
        return Ok(true);
    }
    let used_by_gift =
        sqlx::query("SELECT 1 FROM gifts WHERE photo_id = ?1 AND deleted_at IS NULL")
            .bind(photo_id)
            .fetch_optional(&mut *conn)
            .await?
            .is_some();
    Ok(!used_by_gift && owner_id == user.id)
}

pub async fn download(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
    AppQuery(q): AppQuery<SizeQuery>,
) -> AppResult<Response> {
    if !is_uuid(&id) {
        return Err(AppError::NotFound);
    }
    let thumb = match q.size.as_deref() {
        None | Some("full") => false,
        Some("thumb") => true,
        Some(_) => return Err(AppError::bad_request("size must be thumb or full")),
    };
    let mut conn = state.pool.acquire().await?;
    let owner: Option<String> = sqlx::query_scalar("SELECT owner_id FROM photos WHERE id = ?1")
        .bind(&id)
        .fetch_optional(&mut *conn)
        .await?;
    let owner = owner.ok_or(AppError::NotFound)?;
    if !can_view(&mut conn, &user, &id, &owner).await? {
        return Err(AppError::NotFound);
    }
    drop(conn);
    let path = if thumb {
        photos::thumb_path(&state.config, &id)
    } else {
        photos::full_path(&state.config, &id)
    };
    let bytes = tokio::fs::read(&path).await.map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            AppError::NotFound
        } else {
            AppError::from(e)
        }
    })?;
    let mut resp = bytes.into_response();
    let h = resp.headers_mut();
    h.insert(CONTENT_TYPE, HeaderValue::from_static("image/jpeg"));
    h.insert(
        CACHE_CONTROL,
        HeaderValue::from_static("private, max-age=86400"),
    );
    h.insert(
        HeaderName::from_static("x-content-type-options"),
        HeaderValue::from_static("nosniff"),
    );
    Ok(resp)
}
