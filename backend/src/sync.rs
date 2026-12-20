//! Offline-first sync: pull (snapshot / delta) and push (idempotent ops with field-level merge).

use serde_json::{Map, Value, json};
use sqlx::{Row, SqliteConnection, SqlitePool};

use crate::auth::CurrentUser;
use crate::db::{begin_write, current_seq};
use crate::entities::defs::{self, ALL, EntityDef, EntityKind};
use crate::entities::engine::{
    self, Bv, Rec, canonical, fetch_raw, is_deleted, select_raw, select_visible_gifts, view,
};
use crate::error::{AppError, AppResult};
use crate::privacy;
use crate::util::{is_uuid, now_ts};

pub const MAX_OPS: usize = 500;

// ───────────────────────────── pull ─────────────────────────────

pub async fn pull(
    conn: &mut SqliteConnection,
    viewer: &CurrentUser,
    since: i64,
) -> AppResult<Value> {
    // First statement of the read transaction pins the snapshot; the cursor belongs to it.
    let cursor = current_seq(conn).await?;
    let full = since <= 0;
    let mut changes = Map::new();
    let mut deleted = Map::new();
    for def in ALL {
        if def.kind == EntityKind::Gift {
            let recs = if full {
                select_visible_gifts(conn, viewer, "1 = 1", &[]).await?
            } else {
                select_visible_gifts(conn, viewer, "t.seq > ?3", &[Bv::I(since)]).await?
            };
            changes.insert(
                def.name.into(),
                Value::Array(recs.into_iter().map(Value::Object).collect()),
            );
            continue;
        }
        let recs = if full {
            select_raw(conn, def, "t.deleted_at IS NULL", &[]).await?
        } else {
            select_raw(
                conn,
                def,
                "t.deleted_at IS NULL AND t.seq > ?1",
                &[Bv::I(since)],
            )
            .await?
        };
        changes.insert(
            def.name.into(),
            Value::Array(
                recs.into_iter()
                    .map(|r| Value::Object(view(def, r, viewer)))
                    .collect(),
            ),
        );
        let ids: Vec<String> = if full {
            Vec::new()
        } else {
            let sql = format!(
                "SELECT id FROM {} WHERE deleted_at IS NOT NULL AND seq > ?1 ORDER BY seq, id",
                def.table
            );
            sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
                .bind(since)
                .fetch_all(&mut *conn)
                .await?
        };
        deleted.insert(def.name.into(), json!(ids));
    }
    let gift_ids = privacy::visible_ids(conn, viewer).await?;
    Ok(
        json!({ "cursor": cursor, "full": full, "changes": changes, "deleted": deleted, "gift_ids": gift_ids }),
    )
}

// ───────────────────────────── push ─────────────────────────────

struct Op {
    op_id: String,
    def: &'static EntityDef,
    id: String,
    action: String,
    base_version: Option<i64>,
    base: Rec,
    changes: Rec,
}

fn rejected_json(op_id: &str, e: &AppError) -> Value {
    json!({ "op_id": op_id, "status": "rejected", "error": e.body() })
}

fn parse_op(v: &Value) -> Result<Op, (String, AppError)> {
    let op_id = v
        .get("op_id")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let bad = |field: &str| (op_id.clone(), AppError::validation(field, "invalid"));
    if !is_uuid(&op_id) {
        return Err(bad("op_id"));
    }
    let def = v
        .get("entity")
        .and_then(Value::as_str)
        .and_then(defs::by_name)
        .ok_or_else(|| bad("entity"))?;
    let id = v
        .get("id")
        .and_then(Value::as_str)
        .filter(|s| is_uuid(s))
        .ok_or_else(|| bad("id"))?
        .to_string();
    let action = match v.get("action").and_then(Value::as_str) {
        Some(a @ ("create" | "update" | "delete")) => a.to_string(),
        _ => return Err(bad("action")),
    };
    let base_version = match v.get("base_version") {
        None | Some(Value::Null) => None,
        Some(b) => Some(b.as_i64().ok_or_else(|| bad("base_version"))?),
    };
    let object = |key: &str| -> Result<Rec, (String, AppError)> {
        match v.get(key) {
            None | Some(Value::Null) => Ok(Rec::new()),
            Some(Value::Object(m)) => Ok(m.clone()),
            Some(_) => Err(bad(key)),
        }
    };
    let (base, changes) = (object("base")?, object("changes")?);
    Ok(Op {
        op_id: op_id.clone(),
        def,
        id,
        action,
        base_version,
        base,
        changes,
    })
}

enum Outcome {
    Applied(Option<Rec>),
    Conflict { record: Rec, conflicts: Vec<Value> },
}

pub async fn push(pool: &SqlitePool, user: &CurrentUser, ops: &[Value]) -> AppResult<Value> {
    if ops.len() > MAX_OPS {
        return Err(AppError::validation("ops", "out_of_range"));
    }
    let mut results = Vec::with_capacity(ops.len());
    for raw in ops {
        results.push(process_op(pool, user, raw).await?);
    }
    Ok(json!({ "results": results }))
}

async fn process_op(pool: &SqlitePool, user: &CurrentUser, raw: &Value) -> AppResult<Value> {
    let op = match parse_op(raw) {
        Ok(op) => op,
        Err((op_id, e)) => return Ok(rejected_json(&op_id, &e)),
    };
    let mut tx = begin_write(pool).await?;

    if let Some(row) = sqlx::query("SELECT user_id, response FROM sync_ops WHERE op_id = ?1")
        .bind(&op.op_id)
        .fetch_optional(&mut *tx)
        .await?
    {
        if row.get::<String, _>("user_id") != user.id {
            return Ok(rejected_json(
                &op.op_id,
                &AppError::Conflict("op_id already used".into()),
            ));
        }
        let mut stored: Value = serde_json::from_str(&row.get::<String, _>("response"))
            .unwrap_or_else(|_| json!({ "op_id": op.op_id }));
        stored["status"] = Value::from("duplicate");
        match engine::fetch_view(&mut tx, op.def, user, &op.id).await? {
            Some(rec) => stored["record"] = Value::Object(rec),
            None => {
                if let Some(o) = stored.as_object_mut() {
                    o.remove("record");
                }
            }
        }
        return Ok(stored);
    }

    let outcome = match apply(&mut tx, user, &op).await {
        Ok(o) => o,
        Err(AppError::Internal(m)) => return Err(AppError::Internal(m)),
        Err(e) => return Ok(rejected_json(&op.op_id, &e)),
    };
    let result = match outcome {
        Outcome::Applied(record) => {
            let mut r = json!({ "op_id": op.op_id, "status": "applied" });
            if let Some(rec) = record {
                r["record"] = Value::Object(rec);
            }
            r
        }
        Outcome::Conflict { record, conflicts } => {
            json!({ "op_id": op.op_id, "status": "conflict", "record": Value::Object(record), "conflicts": conflicts })
        }
    };
    sqlx::query(
        "INSERT INTO sync_ops (op_id, user_id, created_at, response) VALUES (?1, ?2, ?3, ?4)",
    )
    .bind(&op.op_id)
    .bind(&user.id)
    .bind(now_ts())
    .bind(result.to_string())
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(result)
}

async fn visible(
    conn: &mut SqliteConnection,
    def: &EntityDef,
    user: &CurrentUser,
    id: &str,
) -> AppResult<bool> {
    if def.kind == EntityKind::Gift {
        privacy::is_visible(conn, user, id).await
    } else {
        Ok(true)
    }
}

fn int_of(rec: &Rec, key: &str) -> i64 {
    rec.get(key).and_then(Value::as_i64).unwrap_or(0)
}

async fn apply(
    tx: &mut sqlx::Transaction<'static, sqlx::Sqlite>,
    user: &CurrentUser,
    op: &Op,
) -> AppResult<Outcome> {
    let def = op.def;
    let existing = fetch_raw(tx, def, &op.id).await?;
    match op.action.as_str() {
        "create" => match existing {
            None => {
                let mut body = op.changes.clone();
                body.insert("id".into(), Value::from(op.id.clone()));
                Ok(Outcome::Applied(Some(
                    engine::create(tx, def, user, &body).await?,
                )))
            }
            Some(raw) => {
                if is_deleted(&raw) || !visible(tx, def, user, &op.id).await? {
                    return Err(AppError::Conflict(
                        "A record with this id already exists".into(),
                    ));
                }
                // A retried create of an existing record behaves like an update against version 1.
                merge_update(tx, user, op, raw, Some(1), &Rec::new()).await
            }
        },
        "update" => {
            let raw = existing
                .filter(|r| !is_deleted(r))
                .ok_or(AppError::NotFound)?;
            if !visible(tx, def, user, &op.id).await? {
                return Err(AppError::NotFound);
            }
            merge_update(tx, user, op, raw, op.base_version, &op.base).await
        }
        _ => {
            let Some(raw) = existing else {
                return Ok(Outcome::Applied(None));
            };
            if is_deleted(&raw) {
                return Ok(Outcome::Applied(None));
            }
            if !visible(tx, def, user, &op.id).await? {
                return Err(AppError::NotFound);
            }
            if let Some(bv) = op.base_version
                && bv != int_of(&raw, "version")
            {
                return Ok(Outcome::Conflict {
                    record: view(def, raw, user),
                    conflicts: Vec::new(),
                });
            }
            engine::delete(tx, def, user, &op.id, None).await?;
            Ok(Outcome::Applied(None))
        }
    }
}

/// Field-level three-way merge. For every changed field: already equal on the server → nothing
/// to do; server still equals `base` → apply; otherwise → conflict. Returns the fields to apply,
/// or the conflict list (in which case nothing may be applied).
pub fn three_way_merge(current: &Rec, base: &Rec, changes: &Rec) -> Result<Rec, Vec<Value>> {
    let mut effective = Rec::new();
    let mut conflicts = Vec::new();
    for (field, mine) in changes {
        let Some(theirs) = current.get(field) else {
            // Unknown field: let the engine reject it with `forbidden_field`.
            effective.insert(field.clone(), mine.clone());
            continue;
        };
        let base_val = base.get(field).cloned().unwrap_or(Value::Null);
        if canonical(field, theirs) == canonical(field, mine) {
            continue;
        }
        if canonical(field, theirs) == canonical(field, &base_val) {
            effective.insert(field.clone(), mine.clone());
        } else {
            conflicts
                .push(json!({ "field": field, "base": base_val, "mine": mine, "theirs": theirs }));
        }
    }
    if conflicts.is_empty() {
        Ok(effective)
    } else {
        Err(conflicts)
    }
}

/// Applies `op.changes` to the current server record (merging when the base version is stale).
async fn merge_update(
    tx: &mut SqliteConnection,
    user: &CurrentUser,
    op: &Op,
    raw: Rec,
    base_version: Option<i64>,
    base: &Rec,
) -> AppResult<Outcome> {
    let def = op.def;
    let server_version = int_of(&raw, "version");
    let current = view(def, raw, user);
    let effective = if base_version == Some(server_version) {
        op.changes.clone()
    } else {
        match three_way_merge(&current, base, &op.changes) {
            Ok(e) => e,
            Err(conflicts) => {
                return Ok(Outcome::Conflict {
                    record: current,
                    conflicts,
                });
            }
        }
    };
    let rec = engine::update(tx, def, user, &op.id, &effective, Some(server_version)).await?;
    Ok(Outcome::Applied(Some(rec)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(v: Value) -> Rec {
        v.as_object().unwrap().clone()
    }

    #[test]
    fn untouched_fields_apply_and_equal_fields_are_skipped() {
        let current = rec(json!({ "title": "T", "store": "Server", "category": "c", "price": 5 }));
        let base = rec(json!({ "title": "T", "category": "x", "price": 5 }));
        let changes = rec(json!({ "title": "Mine", "category": "c", "price": 7 }));
        let merged = three_way_merge(&current, &base, &changes).unwrap();
        // category already equals mine → skipped; title and price untouched by others → applied
        assert_eq!(
            Value::Object(merged),
            json!({ "title": "Mine", "price": 7 })
        );
    }

    #[test]
    fn divergent_field_conflicts_and_reports_all_conflicts() {
        let current = rec(json!({ "title": "Theirs", "store": "Theirs store", "category": null }));
        let base = rec(json!({ "title": "Old", "store": "Old store" }));
        let changes = rec(json!({ "title": "Mine", "store": "Mine store", "category": "new" }));
        let conflicts = three_way_merge(&current, &base, &changes).unwrap_err();
        let fields: Vec<&str> = conflicts
            .iter()
            .map(|c| c["field"].as_str().unwrap())
            .collect();
        assert_eq!(fields, vec!["store", "title"]);
        assert_eq!(
            conflicts[1],
            json!({ "field": "title", "base": "Old", "mine": "Mine", "theirs": "Theirs" })
        );
    }

    #[test]
    fn missing_base_means_null_and_collections_compare_as_sets() {
        let current = rec(
            json!({ "note": null, "recipients": [{ "person_id": "b", "share_amount": null }, { "person_id": "a", "share_amount": null }] }),
        );
        let changes =
            rec(json!({ "note": "n", "recipients": [{ "person_id": "a" }, { "person_id": "b" }] }));
        let merged = three_way_merge(&current, &Rec::new(), &changes).unwrap();
        assert_eq!(Value::Object(merged), json!({ "note": "n" }));
        let current = rec(json!({ "note": "other" }));
        assert!(three_way_merge(&current, &Rec::new(), &rec(json!({ "note": "n" }))).is_err());
    }

    #[test]
    fn unknown_fields_are_passed_on_for_rejection() {
        let merged = three_way_merge(
            &rec(json!({ "a": 1 })),
            &Rec::new(),
            &rec(json!({ "zzz": 1 })),
        )
        .unwrap();
        assert!(merged.contains_key("zzz"));
    }
}
