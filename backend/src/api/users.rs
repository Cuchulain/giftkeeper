//! User administration.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use serde_json::{Map, Value, json};
use sqlx::{Row, SqliteConnection};

use super::auth::{default_locale, validate_display_name, validate_locale, validate_username};
use super::extract::AppJson;
use crate::auth::CurrentUser;
use crate::auth::password::{hash_async, validate_password};
use crate::db::{begin_write, next_seq};
use crate::error::{AppError, AppResult, Fields};
use crate::state::AppState;
use crate::util::{is_uuid, new_id, now_ts};

const USER_COLS: &str = "id, username, display_name, role, person_id, locale, disabled, created_at";

fn user_json(r: &sqlx::sqlite::SqliteRow) -> Value {
    json!({
        "id": r.get::<String, _>("id"),
        "username": r.get::<String, _>("username"),
        "display_name": r.get::<String, _>("display_name"),
        "role": r.get::<String, _>("role"),
        "person_id": r.get::<Option<String>, _>("person_id"),
        "locale": r.get::<String, _>("locale"),
        "disabled": r.get::<i64, _>("disabled") != 0,
        "created_at": r.get::<String, _>("created_at"),
    })
}

pub async fn list(State(state): State<AppState>, _user: CurrentUser) -> AppResult<Json<Value>> {
    let rows = sqlx::query("SELECT id, username, display_name, role, person_id, disabled FROM users ORDER BY display_name COLLATE NOCASE, id")
        .fetch_all(&state.pool)
        .await?;
    Ok(Json(Value::Array(
        rows.iter()
            .map(|r| {
                json!({
                    "id": r.get::<String, _>("id"),
                    "username": r.get::<String, _>("username"),
                    "display_name": r.get::<String, _>("display_name"),
                    "role": r.get::<String, _>("role"),
                    "person_id": r.get::<Option<String>, _>("person_id"),
                    "disabled": r.get::<i64, _>("disabled") != 0,
                })
            })
            .collect(),
    )))
}

async fn person_exists(conn: &mut SqliteConnection, id: &str) -> AppResult<bool> {
    Ok(
        sqlx::query("SELECT 1 FROM people WHERE id = ?1 AND deleted_at IS NULL")
            .bind(id)
            .fetch_optional(conn)
            .await?
            .is_some(),
    )
}

/// A user's linked person decides what gifts they may see and which budgets are masked.
/// When the link changes, re-sync every gift (and the affected people) so clients refetch
/// visibility and masked values. Versions stay untouched; only `seq` moves.
async fn resync_after_link_change(
    conn: &mut SqliteConnection,
    old: Option<&str>,
    new: Option<&str>,
) -> AppResult<()> {
    let seq = next_seq(conn).await?;
    sqlx::query("UPDATE gifts SET seq = ?1 WHERE deleted_at IS NULL")
        .bind(seq)
        .execute(&mut *conn)
        .await?;
    for pid in [old, new].into_iter().flatten() {
        sqlx::query("UPDATE people SET seq = ?1 WHERE id = ?2")
            .bind(seq)
            .bind(pid)
            .execute(&mut *conn)
            .await?;
        sqlx::query("UPDATE event_recipients SET seq = ?1 WHERE person_id = ?2")
            .bind(seq)
            .bind(pid)
            .execute(&mut *conn)
            .await?;
    }
    Ok(())
}

pub async fn create(
    State(state): State<AppState>,
    admin: CurrentUser,
    AppJson(body): AppJson<Map<String, Value>>,
) -> AppResult<(StatusCode, Json<Value>)> {
    admin.require_admin()?;
    let mut fields = Fields::new();
    let allowed = [
        "username",
        "display_name",
        "password",
        "role",
        "person_id",
        "locale",
    ];
    for k in body.keys() {
        if !allowed.contains(&k.as_str()) {
            fields.insert(k.clone(), "forbidden_field".into());
        }
    }
    if !fields.is_empty() {
        return Err(AppError::Validation(fields));
    }
    let str_field = |k: &str| body.get(k).and_then(Value::as_str);
    let username =
        str_field("username").ok_or_else(|| AppError::validation("username", "required"))?;
    validate_username(username)?;
    let display_name = validate_display_name(
        str_field("display_name")
            .ok_or_else(|| AppError::validation("display_name", "required"))?,
    )?;
    let password =
        str_field("password").ok_or_else(|| AppError::validation("password", "required"))?;
    validate_password("password", password)?;
    let role = match str_field("role") {
        Some(r @ ("admin" | "member")) => r,
        Some(_) => return Err(AppError::validation("role", "invalid")),
        None => return Err(AppError::validation("role", "required")),
    };
    let person_id = match body.get("person_id") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) if is_uuid(s) => Some(s.clone()),
        Some(_) => return Err(AppError::validation("person_id", "invalid")),
    };
    let hash = hash_async(password.to_string()).await?;
    let mut tx = begin_write(&state.pool).await?;
    let locale = match str_field("locale") {
        Some(l) => {
            validate_locale(l)?;
            l.to_string()
        }
        None => default_locale(&mut tx).await?,
    };
    if let Some(p) = &person_id {
        if !person_exists(&mut tx, p).await? {
            return Err(AppError::validation("person_id", "unknown_reference"));
        }
        if sqlx::query("SELECT 1 FROM users WHERE person_id = ?1")
            .bind(p)
            .fetch_optional(&mut *tx)
            .await?
            .is_some()
        {
            return Err(AppError::Conflict(
                "The person is already linked to another user".into(),
            ));
        }
    }
    if sqlx::query("SELECT 1 FROM users WHERE username = ?1")
        .bind(username)
        .fetch_optional(&mut *tx)
        .await?
        .is_some()
    {
        return Err(AppError::Conflict("Username already taken".into()));
    }
    let id = new_id();
    let now = now_ts();
    sqlx::query("INSERT INTO users (id, username, display_name, password_hash, role, person_id, locale, disabled, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, ?8, ?8)")
        .bind(&id)
        .bind(username)
        .bind(&display_name)
        .bind(&hash)
        .bind(role)
        .bind(&person_id)
        .bind(&locale)
        .bind(&now)
        .execute(&mut *tx)
        .await?;
    if person_id.is_some() {
        resync_after_link_change(&mut tx, None, person_id.as_deref()).await?;
    }
    let row = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT {USER_COLS} FROM users WHERE id = ?1"
    )))
    .bind(&id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(user_json(&row))))
}

async fn other_active_admins(conn: &mut SqliteConnection, id: &str) -> AppResult<i64> {
    Ok(sqlx::query_scalar(
        "SELECT COUNT(*) FROM users WHERE role = 'admin' AND disabled = 0 AND id != ?1",
    )
    .bind(id)
    .fetch_one(conn)
    .await?)
}

pub async fn update(
    State(state): State<AppState>,
    admin: CurrentUser,
    Path(id): Path<String>,
    AppJson(body): AppJson<Map<String, Value>>,
) -> AppResult<Json<Value>> {
    admin.require_admin()?;
    let mut fields = Fields::new();
    let allowed = [
        "display_name",
        "role",
        "person_id",
        "disabled",
        "password",
        "locale",
    ];
    for k in body.keys() {
        if !allowed.contains(&k.as_str()) {
            fields.insert(k.clone(), "forbidden_field".into());
        }
    }
    if !fields.is_empty() {
        return Err(AppError::Validation(fields));
    }
    let new_password = match body.get("password") {
        None => None,
        Some(Value::String(p)) => {
            validate_password("password", p)?;
            Some(hash_async(p.clone()).await?)
        }
        Some(_) => return Err(AppError::validation("password", "invalid")),
    };
    let mut tx = begin_write(&state.pool).await?;
    let cur = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT {USER_COLS} FROM users WHERE id = ?1"
    )))
    .bind(&id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(AppError::NotFound)?;
    let was_active_admin =
        cur.get::<String, _>("role") == "admin" && cur.get::<i64, _>("disabled") == 0;
    let mut display_name: String = cur.get("display_name");
    let mut role: String = cur.get("role");
    let mut person_id: Option<String> = cur.get("person_id");
    let old_person = person_id.clone();
    let mut disabled = cur.get::<i64, _>("disabled") != 0;
    let mut locale: String = cur.get("locale");
    for (k, v) in &body {
        match k.as_str() {
            "display_name" => display_name = validate_display_name(v.as_str().unwrap_or_default())?,
            "role" => match v.as_str() {
                Some(r @ ("admin" | "member")) => role = r.to_string(),
                _ => return Err(AppError::validation("role", "invalid")),
            },
            "person_id" => match v {
                Value::Null => person_id = None,
                Value::String(s) if is_uuid(s) => person_id = Some(s.clone()),
                _ => return Err(AppError::validation("person_id", "invalid")),
            },
            "disabled" => {
                disabled = v
                    .as_bool()
                    .ok_or_else(|| AppError::validation("disabled", "invalid"))?
            }
            "locale" => {
                let l = v.as_str().unwrap_or_default();
                validate_locale(l)?;
                locale = l.to_string();
            }
            _ => {}
        }
    }
    if was_active_admin
        && (role != "admin" || disabled)
        && other_active_admins(&mut tx, &id).await? == 0
    {
        return Err(AppError::Conflict(
            "The last active administrator cannot be demoted or disabled".into(),
        ));
    }
    if person_id != old_person
        && let Some(p) = &person_id
    {
        if !person_exists(&mut tx, p).await? {
            return Err(AppError::validation("person_id", "unknown_reference"));
        }
        if sqlx::query("SELECT 1 FROM users WHERE person_id = ?1 AND id != ?2")
            .bind(p)
            .bind(&id)
            .fetch_optional(&mut *tx)
            .await?
            .is_some()
        {
            return Err(AppError::Conflict(
                "The person is already linked to another user".into(),
            ));
        }
    }
    sqlx::query("UPDATE users SET display_name = ?1, role = ?2, person_id = ?3, disabled = ?4, locale = ?5, updated_at = ?6 WHERE id = ?7")
        .bind(&display_name)
        .bind(&role)
        .bind(&person_id)
        .bind(i64::from(disabled))
        .bind(&locale)
        .bind(now_ts())
        .bind(&id)
        .execute(&mut *tx)
        .await?;
    if let Some(h) = &new_password {
        sqlx::query("UPDATE users SET password_hash = ?1 WHERE id = ?2")
            .bind(h)
            .bind(&id)
            .execute(&mut *tx)
            .await?;
    }
    if disabled || new_password.is_some() {
        sqlx::query("DELETE FROM sessions WHERE user_id = ?1")
            .bind(&id)
            .execute(&mut *tx)
            .await?;
    }
    if person_id != old_person {
        resync_after_link_change(&mut tx, old_person.as_deref(), person_id.as_deref()).await?;
    }
    let row = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT {USER_COLS} FROM users WHERE id = ?1"
    )))
    .bind(&id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(user_json(&row)))
}

pub async fn delete(
    State(state): State<AppState>,
    admin: CurrentUser,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    admin.require_admin()?;
    if id == admin.id {
        return Err(AppError::Conflict(
            "You cannot delete your own account".into(),
        ));
    }
    let mut tx = begin_write(&state.pool).await?;
    let cur = sqlx::query("SELECT role, disabled, person_id FROM users WHERE id = ?1")
        .bind(&id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(AppError::NotFound)?;
    if cur.get::<String, _>("role") == "admin"
        && cur.get::<i64, _>("disabled") == 0
        && other_active_admins(&mut tx, &id).await? == 0
    {
        return Err(AppError::Conflict(
            "The last active administrator cannot be deleted".into(),
        ));
    }
    // Photos of the user disappear with the account; detach them from records first (re-synced).
    let photo_ids: Vec<String> = sqlx::query_scalar("SELECT id FROM photos WHERE owner_id = ?1")
        .bind(&id)
        .fetch_all(&mut *tx)
        .await?;
    if !photo_ids.is_empty() {
        let seq = next_seq(&mut tx).await?;
        let ids = serde_json::to_string(&photo_ids).map_err(AppError::internal)?;
        for table in ["people", "gifts"] {
            sqlx::query(sqlx::AssertSqlSafe(format!(
                "UPDATE {table} SET photo_id = NULL, version = version + 1, seq = ?1, updated_at = ?2 WHERE deleted_at IS NULL AND photo_id IN (SELECT value FROM json_each(?3))"
            )))
            .bind(seq)
            .bind(now_ts())
            .bind(&ids)
            .execute(&mut *tx)
            .await?;
        }
    }
    // Gifts owned by the user are removed by the foreign-key cascade; clients learn about it
    // from the gift id manifest of the next pull.
    sqlx::query("DELETE FROM users WHERE id = ?1")
        .bind(&id)
        .execute(&mut *tx)
        .await?;
    if cur.get::<Option<String>, _>("person_id").is_some() {
        resync_after_link_change(
            &mut tx,
            cur.get::<Option<String>, _>("person_id").as_deref(),
            None,
        )
        .await?;
    }
    tx.commit().await?;
    for pid in photo_ids {
        crate::photos::remove_files(&state.config, &pid).await;
    }
    Ok(StatusCode::NO_CONTENT)
}
