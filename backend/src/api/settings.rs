//! Settings, year budgets and event templates.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use sqlx::Row;

use super::auth::LOCALES;
use super::extract::{AppJson, AppQuery};
use crate::auth::CurrentUser;
use crate::db::{begin_write, timezone_name};
use crate::entities::validate::validate_field;
use crate::error::{AppError, AppResult, Fields};
use crate::solstice::december_solstice_date;
use crate::state::AppState;
use crate::util::{is_valid_timezone, now_ts, today_in};

/// Instance currencies (ISO 4217) the app supports. Amounts are stored in hundredths, so only currencies with
/// two minor digits are allowed.
pub const CURRENCIES: &[&str] = &[
    "CZK", "EUR", "USD", "GBP", "CHF", "PLN", "HUF", "SEK", "NOK", "DKK", "RON", "CAD", "AUD",
    "NZD",
];

async fn read_settings(conn: &mut sqlx::SqliteConnection) -> AppResult<Value> {
    let mut out = Map::new();
    for key in ["currency", "timezone", "default_locale"] {
        let v = crate::db::setting(conn, key).await?.unwrap_or(Value::Null);
        out.insert(key.into(), v);
    }
    out.insert("currencies".into(), json!(CURRENCIES));
    Ok(Value::Object(out))
}

pub async fn get(State(state): State<AppState>, _user: CurrentUser) -> AppResult<Json<Value>> {
    let mut conn = state.pool.acquire().await?;
    Ok(Json(read_settings(&mut conn).await?))
}

pub async fn patch(
    State(state): State<AppState>,
    admin: CurrentUser,
    AppJson(body): AppJson<Map<String, Value>>,
) -> AppResult<Json<Value>> {
    admin.require_admin()?;
    let mut errors = Fields::new();
    let mut updates: Vec<(&str, String)> = Vec::new();
    for (k, v) in &body {
        let s = v.as_str();
        match (k.as_str(), s) {
            ("currency", Some(c)) if CURRENCIES.contains(&c) => {
                updates.push(("currency", c.to_string()))
            }
            ("timezone", Some(t)) if is_valid_timezone(t) => {
                updates.push(("timezone", t.to_string()))
            }
            ("default_locale", Some(l)) if LOCALES.contains(&l) => {
                updates.push(("default_locale", l.to_string()))
            }
            ("currency" | "timezone" | "default_locale", _) => {
                errors.insert(k.clone(), "invalid".into());
            }
            _ => {
                errors.insert(k.clone(), "forbidden_field".into());
            }
        }
    }
    if !errors.is_empty() {
        return Err(AppError::Validation(errors));
    }
    let mut tx = begin_write(&state.pool).await?;
    for (k, v) in updates {
        sqlx::query("INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value")
            .bind(k)
            .bind(serde_json::to_string(&v).map_err(AppError::internal)?)
            .execute(&mut *tx)
            .await?;
    }
    let out = read_settings(&mut tx).await?;
    tx.commit().await?;
    Ok(Json(out))
}

pub async fn year_budgets(
    State(state): State<AppState>,
    _user: CurrentUser,
) -> AppResult<Json<Value>> {
    let rows = sqlx::query("SELECT year, budget FROM year_budgets ORDER BY year")
        .fetch_all(&state.pool)
        .await?;
    Ok(Json(Value::Array(
        rows.iter()
            .map(
                |r| json!({ "year": r.get::<i64, _>("year"), "budget": r.get::<i64, _>("budget") }),
            )
            .collect(),
    )))
}

fn parse_year(year: &str) -> AppResult<i64> {
    year.parse::<i64>()
        .ok()
        .filter(|y| (1900..=2200).contains(y))
        .ok_or_else(|| AppError::validation("year", "out_of_range"))
}

pub async fn put_year_budget(
    State(state): State<AppState>,
    _user: CurrentUser,
    Path(year): Path<String>,
    AppJson(body): AppJson<Map<String, Value>>,
) -> AppResult<Json<Value>> {
    let year = parse_year(&year)?;
    if let Some(k) = body.keys().find(|k| k.as_str() != "budget") {
        return Err(AppError::validation(k, "forbidden_field"));
    }
    let money_field = crate::entities::defs::GIFT
        .field("actual_price")
        .expect("money field");
    let budget = match body.get("budget") {
        None | Some(Value::Null) => return Err(AppError::validation("budget", "required")),
        Some(v) => validate_field(money_field, v)
            .map_err(|c| AppError::validation("budget", c))?
            .as_i64()
            .unwrap_or(0),
    };
    sqlx::query("INSERT INTO year_budgets (year, budget, updated_at) VALUES (?1, ?2, ?3) ON CONFLICT(year) DO UPDATE SET budget = excluded.budget, updated_at = excluded.updated_at")
        .bind(year)
        .bind(budget)
        .bind(now_ts())
        .execute(&state.pool)
        .await?;
    Ok(Json(json!({ "year": year, "budget": budget })))
}

pub async fn delete_year_budget(
    State(state): State<AppState>,
    _user: CurrentUser,
    Path(year): Path<String>,
) -> AppResult<StatusCode> {
    let year = parse_year(&year)?;
    sqlx::query("DELETE FROM year_budgets WHERE year = ?1")
        .bind(year)
        .execute(&state.pool)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct TemplateQuery {
    year: Option<i32>,
}

pub async fn event_templates(
    State(state): State<AppState>,
    user: CurrentUser,
    AppQuery(q): AppQuery<TemplateQuery>,
) -> AppResult<Json<Value>> {
    let mut conn = state.pool.acquire().await?;
    let tz = timezone_name(&mut conn).await?;
    let year = q.year.unwrap_or_else(|| i32::from(today_in(&tz).year()));
    if !(1900..=2200).contains(&year) {
        return Err(AppError::validation("year", "out_of_range"));
    }
    Ok(Json(templates(year, &user.locale, &tz)))
}

pub fn templates(year: i32, locale: &str, tz: &str) -> Value {
    let cs = locale != "en";
    let name = |c: &'static str, e: &'static str| if cs { c } else { e };
    let yule = december_solstice_date(year, tz).to_string();
    json!([
        { "kind": "yule", "name": name("Yule", "Yule"), "icon": "sun-snow", "color": "#b08d3c", "date": yule, "recurring": true },
        { "kind": "christmas", "name": name("Vánoce", "Christmas"), "icon": "tree-pine", "color": "#2f5d50", "date": format!("{year:04}-12-24"), "recurring": true },
        { "kind": "birthday", "name": name("Narozeniny", "Birthday"), "icon": "cake", "color": "#7a2e3a", "date": null, "recurring": true },
        { "kind": "nameday", "name": name("Svátek", "Name day"), "icon": "flower", "color": "#a8567a", "date": null, "recurring": true },
        { "kind": "anniversary", "name": name("Výročí", "Anniversary"), "icon": "heart", "color": "#c0504d", "date": null, "recurring": true },
        { "kind": "custom", "name": name("Vlastní událost", "Custom event"), "icon": "gift", "color": "#5b6b7a", "date": null, "recurring": false },
    ])
}
