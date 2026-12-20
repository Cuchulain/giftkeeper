//! REST collections for the syncable entities, gift history and event cloning.

use std::collections::HashMap;

use axum::Json;
use axum::Router;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use serde_json::{Map, Value, json};
use sqlx::Row;

use super::extract::{AppJson, AppQuery};
use crate::auth::CurrentUser;
use crate::db::{begin_write, next_seq, timezone_name};
use crate::entities::defs::{self, EntityDef, EntityKind};
use crate::entities::engine::{self, Rec, select_raw};
use crate::error::{AppError, AppResult};
use crate::giftquery;
use crate::privacy;
use crate::solstice::december_solstice_date;
use crate::state::AppState;
use crate::util::{is_uuid, new_id, now_ts};

type Params = HashMap<String, String>;

fn collection(def: &'static EntityDef, path: &'static str) -> Router<AppState> {
    let item = format!("{path}/{{id}}");
    Router::new()
        .route(
            path,
            get(
                move |State(s): State<AppState>, u: CurrentUser, AppQuery(q): AppQuery<Params>| {
                    list_h(def, s, u, q)
                },
            )
            .post(
                move |State(s): State<AppState>,
                      u: CurrentUser,
                      AppJson(b): AppJson<Map<String, Value>>| {
                    create_h(def, s, u, b)
                },
            ),
        )
        .route(
            &item,
            get(
                move |State(s): State<AppState>, u: CurrentUser, Path(id): Path<String>| {
                    get_h(def, s, u, id)
                },
            )
            .patch(
                move |State(s): State<AppState>,
                      u: CurrentUser,
                      Path(id): Path<String>,
                      AppJson(b): AppJson<Map<String, Value>>| {
                    update_h(def, s, u, id, b)
                },
            )
            .delete(
                move |State(s): State<AppState>,
                      u: CurrentUser,
                      Path(id): Path<String>,
                      AppQuery(q): AppQuery<Params>| delete_h(def, s, u, id, q),
            ),
        )
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .merge(collection(&defs::GROUP, "/api/groups"))
        .merge(collection(&defs::PERSON, "/api/people"))
        .merge(collection(&defs::SEASON, "/api/seasons"))
        .merge(collection(&defs::EVENT, "/api/events"))
        .merge(collection(&defs::EVENT_RECIPIENT, "/api/event-recipients"))
        .merge(collection(&defs::GIFT, "/api/gifts"))
        .route("/api/gifts/{id}/history", get(gift_history))
        .route("/api/events/{id}/clone", post(clone_event))
}

async fn list_h(
    def: &'static EntityDef,
    state: AppState,
    user: CurrentUser,
    q: Params,
) -> AppResult<Json<Value>> {
    let mut conn = state.pool.acquire().await?;
    let recs = if def.kind == EntityKind::Gift {
        giftquery::query(&mut conn, &user, &q).await?
    } else {
        let include_archived = matches!(
            q.get("include_archived").map(String::as_str),
            Some("true" | "1")
        );
        engine::list(&mut conn, def, &user, include_archived).await?
    };
    Ok(Json(Value::Array(
        recs.into_iter().map(Value::Object).collect(),
    )))
}

async fn get_h(
    def: &'static EntityDef,
    state: AppState,
    user: CurrentUser,
    id: String,
) -> AppResult<Json<Value>> {
    let mut conn = state.pool.acquire().await?;
    Ok(Json(Value::Object(
        engine::get(&mut conn, def, &user, &id).await?,
    )))
}

async fn create_h(
    def: &'static EntityDef,
    state: AppState,
    user: CurrentUser,
    body: Map<String, Value>,
) -> AppResult<(StatusCode, Json<Value>)> {
    let mut tx = begin_write(&state.pool).await?;
    let rec = engine::create(&mut tx, def, &user, &body).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(Value::Object(rec))))
}

fn version_of(body: &Map<String, Value>) -> AppResult<Option<i64>> {
    match body.get("version") {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v
            .as_i64()
            .map(Some)
            .ok_or_else(|| AppError::validation("version", "invalid")),
    }
}

async fn update_h(
    def: &'static EntityDef,
    state: AppState,
    user: CurrentUser,
    id: String,
    body: Map<String, Value>,
) -> AppResult<Json<Value>> {
    let version = version_of(&body)?;
    let mut tx = begin_write(&state.pool).await?;
    let rec = engine::update(&mut tx, def, &user, &id, &body, version).await?;
    tx.commit().await?;
    Ok(Json(Value::Object(rec)))
}

async fn delete_h(
    def: &'static EntityDef,
    state: AppState,
    user: CurrentUser,
    id: String,
    q: Params,
) -> AppResult<StatusCode> {
    let version =
        match q.get("version").filter(|v| !v.is_empty()) {
            None => None,
            Some(v) => Some(v.parse::<i64>().map_err(|_| {
                AppError::bad_request("Query parameter 'version' must be an integer")
            })?),
        };
    let mut tx = begin_write(&state.pool).await?;
    engine::delete(&mut tx, def, &user, &id, version).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn gift_history(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
) -> AppResult<Json<Value>> {
    let mut conn = state.pool.acquire().await?;
    if !privacy::is_visible(&mut conn, &user, &id).await? {
        return Err(AppError::NotFound);
    }
    let rows = sqlx::query(
        "SELECT h.id, h.from_status, h.to_status, h.changed_by, u.display_name AS changed_by_name, h.changed_at \
         FROM gift_status_history h LEFT JOIN users u ON u.id = h.changed_by \
         WHERE h.gift_id = ?1 ORDER BY h.changed_at DESC, h.rowid DESC",
    )
    .bind(&id)
    .fetch_all(&mut *conn)
    .await?;
    Ok(Json(Value::Array(
        rows.iter()
            .map(|r| {
                json!({
                    "id": r.get::<String, _>("id"),
                    "from_status": r.get::<Option<String>, _>("from_status"),
                    "to_status": r.get::<String, _>("to_status"),
                    "changed_by": r.get::<Option<String>, _>("changed_by"),
                    "changed_by_name": r.get::<Option<String>, _>("changed_by_name"),
                    "changed_at": r.get::<String, _>("changed_at"),
                })
            })
            .collect(),
    )))
}

/// Same month/day in `year`; February 29 falls back to February 28.
fn shift_date(date: &str, year: i32) -> String {
    let (m, d) = (&date[5..7], &date[8..10]);
    let d = if m == "02" && d == "29" && jiff::civil::Date::new(year as i16, 2, 29).is_err() {
        "28"
    } else {
        d
    };
    format!("{year:04}-{m}-{d}")
}

async fn clone_event(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
    AppJson(body): AppJson<Map<String, Value>>,
) -> AppResult<(StatusCode, Json<Value>)> {
    for k in body.keys() {
        if !matches!(k.as_str(), "year" | "date" | "name" | "season_id") {
            return Err(AppError::validation(k, "forbidden_field"));
        }
    }
    let year = body
        .get("year")
        .and_then(Value::as_i64)
        .filter(|y| (1900..=2200).contains(y))
        .ok_or_else(|| AppError::validation("year", "required"))? as i32;
    let mut tx = begin_write(&state.pool).await?;
    let source = engine::fetch_raw(&mut tx, &defs::EVENT, &id)
        .await?
        .filter(|r| !engine::is_deleted(r))
        .ok_or(AppError::NotFound)?;
    let s = |k: &str| giftquery::rec_str(&source, k).map(str::to_string);
    let source_date = s("date").unwrap_or_default();
    let date = match body.get("date") {
        None | Some(Value::Null) => {
            if s("kind").as_deref() == Some("yule") {
                let tz = timezone_name(&mut tx).await?;
                december_solstice_date(year, &tz).to_string()
            } else {
                shift_date(&source_date, year)
            }
        }
        Some(Value::String(d)) => d.clone(),
        Some(_) => return Err(AppError::validation("date", "invalid")),
    };
    let src_year = giftquery::rec_int(&source, "year").unwrap_or(0);
    let name = match body.get("name") {
        None | Some(Value::Null) => s("name")
            .unwrap_or_default()
            .replace(&src_year.to_string(), &year.to_string()),
        Some(v) => v
            .as_str()
            .ok_or_else(|| AppError::validation("name", "invalid"))?
            .to_string(),
    };
    let mut new = Rec::new();
    new.insert("name".into(), Value::from(name));
    new.insert("date".into(), Value::from(date));
    new.insert("year".into(), Value::from(year));
    for k in [
        "kind",
        "icon",
        "color",
        "notes",
        "person_id",
        "budget",
        "recurring",
    ] {
        new.insert(k.into(), source.get(k).cloned().unwrap_or(Value::Null));
    }
    new.insert("status".into(), Value::from("active"));
    new.insert("source_event_id".into(), Value::from(id.clone()));
    if let Some(sid) = body.get("season_id") {
        new.insert("season_id".into(), sid.clone());
    }
    let created = engine::create(&mut tx, &defs::EVENT, &user, &new).await?;
    let new_id_str = created["id"].as_str().unwrap_or_default().to_string();

    // Recipients are copied with their real budgets, bypassing the viewer mask: the clone must
    // not lose a budget just because the cloning user is the recipient and cannot see it.
    let recipients = select_raw(&mut tx, &defs::EVENT_RECIPIENT, "t.deleted_at IS NULL AND t.event_id = ?1 AND t.person_id IN (SELECT id FROM people WHERE deleted_at IS NULL)", &[engine::Bv::from(id.as_str())]).await?;
    if !recipients.is_empty() {
        let seq = next_seq(&mut tx).await?;
        let now = now_ts();
        for r in recipients {
            sqlx::query("INSERT INTO event_recipients (id, event_id, person_id, budget, version, seq, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, 1, ?5, ?6, ?6)")
                .bind(new_id())
                .bind(&new_id_str)
                .bind(giftquery::rec_str(&r, "person_id"))
                .bind(giftquery::rec_int(&r, "budget"))
                .bind(seq)
                .bind(&now)
                .execute(&mut *tx)
                .await?;
        }
    }
    tx.commit().await?;
    debug_assert!(is_uuid(&new_id_str));
    Ok((StatusCode::CREATED, Json(Value::Object(created))))
}
