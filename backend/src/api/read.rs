//! Read-model endpoints.

use std::collections::HashMap;

use axum::Json;
use axum::extract::{Path, State};
use serde_json::Value;

use super::extract::AppQuery;
use crate::auth::CurrentUser;
use crate::error::{AppError, AppResult};
use crate::readmodels::{self, Data};
use crate::state::AppState;

async fn load(state: &AppState, user: &CurrentUser) -> AppResult<Data> {
    // One read transaction: all collections come from the same snapshot.
    let mut tx = state.pool.begin().await?;
    let d = Data::load(&mut tx, user).await?;
    tx.commit().await?;
    Ok(d)
}

fn year_param(q: &HashMap<String, String>) -> AppResult<Option<i64>> {
    match q.get("year").filter(|v| !v.is_empty()) {
        None => Ok(None),
        Some(v) => v
            .parse::<i64>()
            .ok()
            .filter(|y| (1900..=2200).contains(y))
            .map(Some)
            .ok_or_else(|| {
                AppError::bad_request("Query parameter 'year' must be a year between 1900 and 2200")
            }),
    }
}

pub async fn dashboard(State(state): State<AppState>, user: CurrentUser) -> AppResult<Json<Value>> {
    Ok(Json(readmodels::dashboard(&load(&state, &user).await?)))
}

pub async fn season_overview(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
) -> AppResult<Json<Value>> {
    Ok(Json(readmodels::season_overview(
        &load(&state, &user).await?,
        &id,
    )?))
}

pub async fn person_summary(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<String>,
) -> AppResult<Json<Value>> {
    Ok(Json(readmodels::person_summary(
        &load(&state, &user).await?,
        &id,
    )?))
}

pub async fn stats(
    State(state): State<AppState>,
    user: CurrentUser,
    AppQuery(q): AppQuery<HashMap<String, String>>,
) -> AppResult<Json<Value>> {
    let year = year_param(&q)?;
    Ok(Json(readmodels::stats(&load(&state, &user).await?, year)))
}

pub async fn budgets(
    State(state): State<AppState>,
    user: CurrentUser,
    AppQuery(q): AppQuery<HashMap<String, String>>,
) -> AppResult<Json<Value>> {
    let year = year_param(&q)?;
    Ok(Json(readmodels::budgets(&load(&state, &user).await?, year)))
}
