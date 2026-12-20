//! CSV / JSON export and JSON import.

use std::collections::HashMap;

use axum::Json;
use axum::extract::State;
use axum::http::HeaderValue;
use axum::http::header::{CONTENT_DISPOSITION, CONTENT_TYPE};
use axum::response::{IntoResponse, Response};
use serde_json::{Map, Value, json};
use sqlx::{Row, SqliteConnection};

use super::extract::{AppJson, AppQuery};
use crate::auth::CurrentUser;
use crate::db::begin_write;
use crate::entities::defs::{self, EVENT, EntityDef, EntityKind, PERSON};
use crate::entities::engine::{self, Rec, select_raw, select_visible_gifts};
use crate::error::{AppError, AppResult};
use crate::giftquery::{self, rec_int, rec_str, recipients_of};
use crate::state::AppState;
use crate::util::now_ts;

pub const EXPORT_FORMAT: &str = "giftkeeper-export";

/// `12345` → `123,45` (Czech decimal comma, no thousands separator).
pub fn format_money(minor: i64) -> String {
    let sign = if minor < 0 { "-" } else { "" };
    let abs = minor.unsigned_abs();
    format!("{sign}{},{:02}", abs / 100, abs % 100)
}

/// Prevents spreadsheet formula injection.
pub fn csv_safe(cell: &str) -> String {
    if cell.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{cell}")
    } else {
        cell.to_string()
    }
}

pub async fn gifts_csv(
    State(state): State<AppState>,
    user: CurrentUser,
    AppQuery(q): AppQuery<HashMap<String, String>>,
) -> AppResult<Response> {
    let mut tx = state.pool.begin().await?;
    let gifts = giftquery::query(&mut tx, &user, &q).await?;
    let events: HashMap<String, Rec> = select_raw(&mut tx, &EVENT, "t.deleted_at IS NULL", &[])
        .await?
        .into_iter()
        .filter_map(|e| Some((rec_str(&e, "id")?.to_string(), e)))
        .collect();
    let people: HashMap<String, Rec> = select_raw(&mut tx, &PERSON, "t.deleted_at IS NULL", &[])
        .await?
        .into_iter()
        .filter_map(|e| Some((rec_str(&e, "id")?.to_string(), e)))
        .collect();
    tx.commit().await?;

    let mut w = csv::WriterBuilder::new()
        .delimiter(b';')
        .terminator(csv::Terminator::CRLF)
        .from_writer(Vec::new());
    let header = [
        "title",
        "status",
        "event",
        "date",
        "recipients",
        "category",
        "priority",
        "estimated",
        "actual",
        "shipping",
        "refunded",
        "payment_status",
        "store",
        "url",
        "order_number",
        "expected_delivery_at",
        "delivered_at",
        "hiding_place",
    ];
    w.write_record(header).map_err(AppError::internal)?;
    let text = |g: &Rec, k: &str| csv_safe(rec_str(g, k).unwrap_or_default());
    let money = |g: &Rec, k: &str| rec_int(g, k).map(format_money).unwrap_or_default();
    for g in &gifts {
        let ev = rec_str(g, "event_id").and_then(|id| events.get(id));
        let recipients: Vec<String> = recipients_of(g)
            .iter()
            .filter_map(|(pid, _)| {
                people
                    .get(pid)
                    .and_then(|p| rec_str(p, "name"))
                    .map(str::to_string)
            })
            .collect();
        w.write_record([
            text(g, "title"),
            text(g, "status"),
            csv_safe(ev.and_then(|e| rec_str(e, "name")).unwrap_or_default()),
            ev.and_then(|e| rec_str(e, "date"))
                .unwrap_or_default()
                .to_string(),
            csv_safe(&recipients.join(", ")),
            text(g, "category"),
            text(g, "priority"),
            money(g, "estimated_price"),
            money(g, "actual_price"),
            money(g, "shipping_cost"),
            money(g, "refunded_amount"),
            text(g, "payment_status"),
            text(g, "store"),
            text(g, "url"),
            text(g, "order_number"),
            text(g, "expected_delivery_at"),
            text(g, "delivered_at"),
            text(g, "hiding_place"),
        ])
        .map_err(AppError::internal)?;
    }
    let body = w.into_inner().map_err(AppError::internal)?;
    let mut out = Vec::with_capacity(body.len() + 3);
    out.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
    out.extend_from_slice(&body);
    let mut resp = out.into_response();
    resp.headers_mut().insert(
        CONTENT_TYPE,
        HeaderValue::from_static("text/csv; charset=utf-8"),
    );
    resp.headers_mut().insert(
        CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment; filename=\"gifts.csv\""),
    );
    Ok(resp)
}

pub async fn data_json(State(state): State<AppState>, user: CurrentUser) -> AppResult<Response> {
    let mut tx = state.pool.begin().await?;
    let mut doc = Map::new();
    doc.insert("format".into(), Value::from(EXPORT_FORMAT));
    doc.insert("version".into(), Value::from(1));
    doc.insert("exported_at".into(), Value::from(now_ts()));
    for (key, def) in [
        ("groups", &defs::GROUP),
        ("people", &defs::PERSON),
        ("seasons", &defs::SEASON),
        ("events", &defs::EVENT),
        ("event_recipients", &defs::EVENT_RECIPIENT),
    ] {
        let recs = engine::list(&mut tx, def, &user, true).await?;
        doc.insert(
            key.into(),
            Value::Array(recs.into_iter().map(Value::Object).collect()),
        );
    }
    let gifts = select_visible_gifts(&mut tx, &user, "1 = 1", &[]).await?;
    doc.insert(
        "gifts".into(),
        Value::Array(gifts.into_iter().map(Value::Object).collect()),
    );
    let rows = sqlx::query("SELECT year, budget, updated_at FROM year_budgets ORDER BY year")
        .fetch_all(&mut *tx)
        .await?;
    doc.insert(
        "year_budgets".into(),
        Value::Array(rows.iter().map(|r| json!({ "year": r.get::<i64, _>("year"), "budget": r.get::<i64, _>("budget"), "updated_at": r.get::<String, _>("updated_at") })).collect()),
    );
    tx.commit().await?;
    let mut resp = Json(Value::Object(doc)).into_response();
    resp.headers_mut().insert(
        CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment; filename=\"giftkeeper-export.json\""),
    );
    Ok(resp)
}

#[derive(Default)]
struct Counts {
    created: u64,
    updated: u64,
    skipped: u64,
}

async fn import_records(
    conn: &mut SqliteConnection,
    user: &CurrentUser,
    def: &'static EntityDef,
    records: &Value,
    counts: &mut Counts,
) -> AppResult<()> {
    let Some(arr) = records.as_array() else {
        if !records.is_null() {
            return Err(AppError::BadRequest(format!(
                "'{}' must be an array",
                def.table
            )));
        }
        return Ok(());
    };
    for item in arr {
        let Some(rec) = item.as_object() else {
            counts.skipped += 1;
            continue;
        };
        let Some(id) = rec
            .get("id")
            .and_then(Value::as_str)
            .filter(|s| crate::util::is_uuid(s))
        else {
            counts.skipped += 1;
            continue;
        };
        // Each record in its own savepoint so a rejected one leaves no partial writes.
        let mut sp = sqlx::Connection::begin(&mut *conn).await?;
        let existing = engine::fetch_raw(&mut sp, def, id).await?;
        let outcome: AppResult<bool> = match existing {
            None => engine::create(&mut sp, def, user, rec).await.map(|_| true),
            Some(raw) => {
                let visible = def.kind != EntityKind::Gift
                    || crate::privacy::is_visible(&mut sp, user, id).await?;
                let newer = rec_str(rec, "updated_at")
                    .zip(rec_str(&raw, "updated_at"))
                    .is_some_and(|(a, b)| a > b);
                if engine::is_deleted(&raw) || !visible || !newer {
                    counts.skipped += 1;
                    sp.rollback().await?;
                    continue;
                }
                let mut body = rec.clone();
                body.remove("version");
                engine::update(&mut sp, def, user, id, &body, None)
                    .await
                    .map(|_| false)
            }
        };
        match outcome {
            Ok(created) => {
                sp.commit().await?;
                if created {
                    counts.created += 1
                } else {
                    counts.updated += 1
                }
            }
            Err(AppError::Internal(m)) => return Err(AppError::Internal(m)),
            Err(_) => {
                sp.rollback().await?;
                counts.skipped += 1;
            }
        }
    }
    Ok(())
}

pub async fn import_json(
    State(state): State<AppState>,
    user: CurrentUser,
    AppJson(doc): AppJson<Value>,
) -> AppResult<Json<Value>> {
    if doc["format"] != EXPORT_FORMAT || doc["version"] != 1 {
        return Err(AppError::BadRequest(
            "Not a GiftKeeper export (format/version mismatch)".into(),
        ));
    }
    let mut counts = Counts::default();
    let mut tx = begin_write(&state.pool).await?;
    for (key, def) in [
        ("groups", &defs::GROUP),
        ("people", &defs::PERSON),
        ("seasons", &defs::SEASON),
        ("events", &defs::EVENT),
        ("event_recipients", &defs::EVENT_RECIPIENT),
        ("gifts", &defs::GIFT),
    ] {
        import_records(&mut tx, &user, def, &doc[key], &mut counts).await?;
    }
    if let Some(rows) = doc["year_budgets"].as_array() {
        let field = defs::GIFT.field("actual_price").expect("money field");
        for r in rows {
            let year = r["year"].as_i64().filter(|y| (1900..=2200).contains(y));
            let budget = crate::entities::validate::validate_field(field, &r["budget"])
                .ok()
                .and_then(|v| v.as_i64());
            let (Some(year), Some(budget)) = (year, budget) else {
                counts.skipped += 1;
                continue;
            };
            let existing: Option<i64> =
                sqlx::query_scalar("SELECT budget FROM year_budgets WHERE year = ?1")
                    .bind(year)
                    .fetch_optional(&mut *tx)
                    .await?;
            match existing {
                Some(b) if b == budget => counts.skipped += 1,
                other => {
                    sqlx::query("INSERT INTO year_budgets (year, budget, updated_at) VALUES (?1, ?2, ?3) ON CONFLICT(year) DO UPDATE SET budget = excluded.budget, updated_at = excluded.updated_at")
                        .bind(year)
                        .bind(budget)
                        .bind(now_ts())
                        .execute(&mut *tx)
                        .await?;
                    if other.is_some() {
                        counts.updated += 1
                    } else {
                        counts.created += 1
                    }
                }
            }
        }
    }
    tx.commit().await?;
    Ok(Json(
        json!({ "created": counts.created, "updated": counts.updated, "skipped": counts.skipped }),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn money_format() {
        assert_eq!(format_money(123450), "1234,50");
        assert_eq!(format_money(5), "0,05");
        assert_eq!(format_money(0), "0,00");
        assert_eq!(format_money(100), "1,00");
    }

    #[test]
    fn csv_injection_prefix() {
        assert_eq!(csv_safe("=SUM(A1)"), "'=SUM(A1)");
        assert_eq!(csv_safe("+1"), "'+1");
        assert_eq!(csv_safe("-1"), "'-1");
        assert_eq!(csv_safe("@x"), "'@x");
        assert_eq!(csv_safe("Book"), "Book");
    }
}
