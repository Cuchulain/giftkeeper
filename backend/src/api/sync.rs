use std::collections::HashMap;

use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::Value;

use super::extract::{AppJson, AppQuery};
use crate::auth::CurrentUser;
use crate::error::AppResult;
use crate::state::AppState;
use crate::sync;

pub async fn pull(
    State(state): State<AppState>,
    user: CurrentUser,
    AppQuery(q): AppQuery<HashMap<String, String>>,
) -> AppResult<Json<Value>> {
    // Absent, empty or undecryptable cursors (e.g. issued before a restart) → full snapshot.
    let since = q
        .get("since")
        .and_then(|c| state.cursors.decode(&user.id, c))
        .unwrap_or(0);
    let mut tx = state.pool.begin().await?;
    let mut out = sync::pull(&mut tx, &user, since).await?;
    tx.commit().await?;
    let seq = out["cursor"].as_i64().unwrap_or(0);
    out["cursor"] = Value::from(state.cursors.encode(&user.id, seq));
    Ok(Json(out))
}

#[derive(Deserialize)]
pub struct PushBody {
    ops: Vec<Value>,
}

pub async fn push(
    State(state): State<AppState>,
    user: CurrentUser,
    AppJson(body): AppJson<PushBody>,
) -> AppResult<Json<Value>> {
    Ok(Json(sync::push(&state.pool, &user, &body.ops).await?))
}
