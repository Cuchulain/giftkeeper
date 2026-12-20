//! Generic entity engine: reads, validated writes, versioning, change sequence, soft delete.
//! The same functions serve REST CRUD, sync push, import and event cloning.

use std::collections::HashMap;

use serde_json::{Map, Value, json};
use sqlx::sqlite::{SqliteArguments, SqliteRow};
use sqlx::{Row, Sqlite, SqliteConnection};

use super::defs::{EntityDef, EntityKind, Field, GIFT_OWNER_ONLY, Kind};
use super::validate::{default_value, validate_field};
use crate::auth::CurrentUser;
use crate::db::next_seq;
use crate::error::{AppError, AppResult, Fields};
use crate::money::{self, GiftFinance};
use crate::privacy;
use crate::util::{is_uuid, new_id, now_ts};

pub type Rec = Map<String, Value>;

/// A bindable SQL value.
#[derive(Clone, Debug)]
pub enum Bv {
    Null,
    S(String),
    I(i64),
}

impl From<&str> for Bv {
    fn from(s: &str) -> Bv {
        Bv::S(s.to_string())
    }
}
impl From<String> for Bv {
    fn from(s: String) -> Bv {
        Bv::S(s)
    }
}
impl From<i64> for Bv {
    fn from(i: i64) -> Bv {
        Bv::I(i)
    }
}

pub fn bind_all<'q>(
    mut q: sqlx::query::Query<'q, Sqlite, SqliteArguments>,
    binds: &[Bv],
) -> sqlx::query::Query<'q, Sqlite, SqliteArguments> {
    for b in binds {
        q = match b {
            Bv::Null => q.bind(Option::<String>::None),
            Bv::S(s) => q.bind(s.clone()),
            Bv::I(i) => q.bind(*i),
        };
    }
    q
}

fn to_bv(v: &Value) -> Bv {
    match v {
        Value::Null => Bv::Null,
        Value::String(s) => Bv::S(s.clone()),
        Value::Bool(b) => Bv::I(i64::from(*b)),
        Value::Number(n) => Bv::I(n.as_i64().unwrap_or(0)),
        other => Bv::S(other.to_string()),
    }
}

/// Keys accepted but ignored on input (server-managed).
const IGNORED_INPUT: &[&str] = &[
    "id",
    "version",
    "seq",
    "created_at",
    "updated_at",
    "deleted_at",
    "created_by",
    "owner_id",
];

// ───────────────────────────── reading ─────────────────────────────

fn select_cols(def: &EntityDef) -> String {
    let mut cols = String::from("t.id, t.version, t.seq, t.created_at, t.updated_at, t.deleted_at");
    for f in def.fields {
        cols.push_str(", t.");
        cols.push_str(f.name);
    }
    cols
}

fn row_to_rec(def: &EntityDef, row: &SqliteRow) -> AppResult<Rec> {
    let mut m = Rec::new();
    m.insert("id".into(), Value::from(row.try_get::<String, _>("id")?));
    m.insert(
        "version".into(),
        Value::from(row.try_get::<i64, _>("version")?),
    );
    m.insert("seq".into(), Value::from(row.try_get::<i64, _>("seq")?));
    m.insert(
        "created_at".into(),
        Value::from(row.try_get::<String, _>("created_at")?),
    );
    m.insert(
        "updated_at".into(),
        Value::from(row.try_get::<String, _>("updated_at")?),
    );
    m.insert(
        "deleted_at".into(),
        row.try_get::<Option<String>, _>("deleted_at")?
            .map_or(Value::Null, Value::from),
    );
    for f in def.fields {
        let v = match f.kind {
            Kind::Money | Kind::Int(..) => row
                .try_get::<Option<i64>, _>(f.name)?
                .map_or(Value::Null, Value::from),
            Kind::Bool => Value::from(row.try_get::<i64, _>(f.name)? != 0),
            _ => row
                .try_get::<Option<String>, _>(f.name)?
                .map_or(Value::Null, Value::from),
        };
        m.insert(f.name.to_string(), v);
    }
    Ok(m)
}

const ORDER_DEFAULT: &str = "t.created_at, t.id";

fn default_order(def: &EntityDef) -> &'static str {
    match def.kind {
        EntityKind::Group => "t.sort_order, t.name COLLATE NOCASE, t.id",
        EntityKind::Person => "t.name COLLATE NOCASE, t.id",
        EntityKind::Season => "t.year DESC, t.name COLLATE NOCASE, t.id",
        EntityKind::Event => "t.date, t.name COLLATE NOCASE, t.id",
        EntityKind::EventRecipient | EntityKind::Gift => ORDER_DEFAULT,
    }
}

/// Raw selection (unmasked, may include deleted rows depending on `where_sql`). Binds start at `?1`.
/// Not privacy-filtered: for gifts use [`select_visible_gifts`] unless the caller checked visibility.
pub async fn select_raw(
    conn: &mut SqliteConnection,
    def: &EntityDef,
    where_sql: &str,
    binds: &[Bv],
) -> AppResult<Vec<Rec>> {
    let sql = format!(
        "SELECT {} FROM {} t WHERE {} ORDER BY {}",
        select_cols(def),
        def.table,
        where_sql,
        default_order(def)
    );
    let rows = bind_all(sqlx::query(sqlx::AssertSqlSafe(sql)), binds)
        .fetch_all(&mut *conn)
        .await?;
    let mut recs = rows
        .iter()
        .map(|r| row_to_rec(def, r))
        .collect::<AppResult<Vec<_>>>()?;
    if def.kind == EntityKind::Gift {
        attach_gift_extras(conn, &mut recs).await?;
    }
    Ok(recs)
}

/// Gifts visible to `viewer` (via the privacy CTE), masked for the viewer. `where_sql` filters on
/// alias `t`; extra binds start at `?3` (`?1`/`?2` are the viewer).
pub async fn select_visible_gifts(
    conn: &mut SqliteConnection,
    viewer: &CurrentUser,
    where_sql: &str,
    binds: &[Bv],
) -> AppResult<Vec<Rec>> {
    let sql = privacy::with_visible(&format!(
        "SELECT {} FROM visible_gifts t WHERE {} ORDER BY {}",
        select_cols(&super::defs::GIFT),
        where_sql,
        ORDER_DEFAULT
    ));
    let mut all = vec![
        Bv::from(viewer.id.as_str()),
        viewer.person_id.as_deref().map_or(Bv::Null, Bv::from),
    ];
    all.extend_from_slice(binds);
    let rows = bind_all(sqlx::query(sqlx::AssertSqlSafe(sql)), &all)
        .fetch_all(&mut *conn)
        .await?;
    let mut recs = rows
        .iter()
        .map(|r| row_to_rec(&super::defs::GIFT, r))
        .collect::<AppResult<Vec<_>>>()?;
    attach_gift_extras(conn, &mut recs).await?;
    Ok(recs
        .into_iter()
        .map(|r| view(&super::defs::GIFT, r, viewer))
        .collect())
}

pub async fn attach_gift_extras(conn: &mut SqliteConnection, recs: &mut [Rec]) -> AppResult<()> {
    if recs.is_empty() {
        return Ok(());
    }
    let ids: Vec<&str> = recs
        .iter()
        .filter_map(|r| r.get("id").and_then(Value::as_str))
        .collect();
    let ids_json = serde_json::to_string(&ids).map_err(AppError::internal)?;
    let rows = sqlx::query(
        "SELECT gr.gift_id, gr.person_id, gr.share_amount FROM gift_recipients gr \
         JOIN people p ON p.id = gr.person_id \
         WHERE p.deleted_at IS NULL AND gr.gift_id IN (SELECT value FROM json_each(?1)) \
         ORDER BY p.name COLLATE NOCASE, p.id",
    )
    .bind(&ids_json)
    .fetch_all(&mut *conn)
    .await?;
    let mut recipients: HashMap<String, Vec<Value>> = HashMap::new();
    for r in rows {
        recipients
            .entry(r.get::<String, _>("gift_id"))
            .or_default()
            .push(json!({
                "person_id": r.get::<String, _>("person_id"),
                "share_amount": r.get::<Option<i64>, _>("share_amount"),
            }));
    }
    let rows = sqlx::query("SELECT gift_id, user_id FROM gift_shares WHERE gift_id IN (SELECT value FROM json_each(?1)) ORDER BY user_id")
        .bind(&ids_json)
        .fetch_all(&mut *conn)
        .await?;
    let mut shares: HashMap<String, Vec<Value>> = HashMap::new();
    for r in rows {
        shares
            .entry(r.get::<String, _>("gift_id"))
            .or_default()
            .push(Value::from(r.get::<String, _>("user_id")));
    }
    for rec in recs.iter_mut() {
        let id = rec
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        rec.insert(
            "recipients".into(),
            Value::Array(recipients.remove(&id).unwrap_or_default()),
        );
        rec.insert(
            "shared_with".into(),
            Value::Array(shares.remove(&id).unwrap_or_default()),
        );
    }
    Ok(())
}

/// One raw row by id (any deletion state), unmasked, with gift extras. NOT privacy-filtered.
pub async fn fetch_raw(
    conn: &mut SqliteConnection,
    def: &EntityDef,
    id: &str,
) -> AppResult<Option<Rec>> {
    let mut recs = select_raw(conn, def, "t.id = ?1", &[Bv::from(id)]).await?;
    Ok(recs.pop())
}

pub fn is_deleted(rec: &Rec) -> bool {
    rec.get("deleted_at").is_some_and(|v| !v.is_null())
}

/// Applies viewer masks and strips internal keys.
pub fn view(def: &EntityDef, mut rec: Rec, viewer: &CurrentUser) -> Rec {
    // Internal bookkeeping never leaves the server (the change sequence would reveal hidden activity).
    rec.remove("deleted_at");
    rec.remove("seq");
    match def.kind {
        EntityKind::Person => {
            if privacy::is_own_person(
                viewer,
                rec.get("id").and_then(Value::as_str).unwrap_or_default(),
            ) {
                rec.insert("default_budget".into(), Value::Null);
            }
        }
        EntityKind::EventRecipient => {
            if privacy::is_own_person(
                viewer,
                rec.get("person_id")
                    .and_then(Value::as_str)
                    .unwrap_or_default(),
            ) {
                rec.insert("budget".into(), Value::Null);
            }
        }
        EntityKind::Gift
            if rec.get("owner_id").and_then(Value::as_str) != Some(viewer.id.as_str()) =>
        {
            rec.insert("private_note".into(), Value::Null);
            rec.insert("shared_with".into(), Value::Array(Vec::new()));
        }
        _ => {}
    }
    rec
}

/// Live record visible to the viewer (404 semantics: `None`), masked.
pub async fn fetch_view(
    conn: &mut SqliteConnection,
    def: &EntityDef,
    viewer: &CurrentUser,
    id: &str,
) -> AppResult<Option<Rec>> {
    let Some(rec) = fetch_raw(conn, def, id).await? else {
        return Ok(None);
    };
    if is_deleted(&rec) {
        return Ok(None);
    }
    if def.kind == EntityKind::Gift && !privacy::is_visible(conn, viewer, id).await? {
        return Ok(None);
    }
    Ok(Some(view(def, rec, viewer)))
}

pub async fn get(
    conn: &mut SqliteConnection,
    def: &EntityDef,
    viewer: &CurrentUser,
    id: &str,
) -> AppResult<Rec> {
    fetch_view(conn, def, viewer, id)
        .await?
        .ok_or(AppError::NotFound)
}

/// Live records of a (non-gift) entity, masked. Gifts: use [`select_visible_gifts`].
pub async fn list(
    conn: &mut SqliteConnection,
    def: &EntityDef,
    viewer: &CurrentUser,
    include_archived: bool,
) -> AppResult<Vec<Rec>> {
    debug_assert!(def.kind != EntityKind::Gift);
    let archived = def.field("archived").is_some() && !include_archived;
    let where_sql = if archived {
        "t.deleted_at IS NULL AND t.archived = 0"
    } else {
        "t.deleted_at IS NULL"
    };
    let recs = select_raw(conn, def, where_sql, &[]).await?;
    Ok(recs.into_iter().map(|r| view(def, r, viewer)).collect())
}

// ───────────────────────────── input parsing ─────────────────────────────

/// Normalised recipients value: `[{person_id, share_amount}]`.
fn parse_recipients(v: &Value) -> Result<Vec<Value>, &'static str> {
    let arr = v.as_array().ok_or("invalid")?;
    if arr.len() > 50 {
        return Err("out_of_range");
    }
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let obj = item.as_object().ok_or("invalid")?;
        if obj.keys().any(|k| k != "person_id" && k != "share_amount") {
            return Err("invalid");
        }
        let pid = obj
            .get("person_id")
            .and_then(Value::as_str)
            .filter(|s| is_uuid(s))
            .ok_or("invalid")?;
        if !seen.insert(pid.to_string()) {
            return Err("invalid");
        }
        let share = match obj.get("share_amount") {
            None | Some(Value::Null) => Value::Null,
            Some(n) => {
                let n = n.as_i64().ok_or("invalid")?;
                if !(0..=super::defs::MAX_MONEY).contains(&n) {
                    return Err("out_of_range");
                }
                Value::from(n)
            }
        };
        out.push(json!({ "person_id": pid, "share_amount": share }));
    }
    Ok(out)
}

fn parse_shared_with(v: &Value) -> Result<Vec<Value>, &'static str> {
    let arr = v.as_array().ok_or("invalid")?;
    if arr.len() > 200 {
        return Err("out_of_range");
    }
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for item in arr {
        let s = item.as_str().filter(|s| is_uuid(s)).ok_or("invalid")?;
        if seen.insert(s.to_string()) {
            out.push(Value::from(s));
        }
    }
    Ok(out)
}

/// Order-independent form of collection-valued fields (`recipients`, `shared_with`), used to
/// compare values and in the sync merge.
pub fn canonical(name: &str, v: &Value) -> Value {
    match (name, v) {
        ("recipients", Value::Array(a)) => {
            // A missing share_amount equals an explicit null.
            let mut a: Vec<Value> = a
                .iter()
                .map(|r| json!({ "person_id": r.get("person_id").cloned().unwrap_or(Value::Null), "share_amount": r.get("share_amount").cloned().unwrap_or(Value::Null) }))
                .collect();
            a.sort_by(|x, y| {
                x.get("person_id")
                    .and_then(Value::as_str)
                    .cmp(&y.get("person_id").and_then(Value::as_str))
            });
            Value::Array(a)
        }
        ("shared_with", Value::Array(a)) => {
            let mut a = a.clone();
            a.sort_by(|x, y| x.as_str().cmp(&y.as_str()));
            Value::Array(a)
        }
        _ => v.clone(),
    }
}

fn values_equal(name: &str, a: &Value, b: &Value) -> bool {
    canonical(name, a) == canonical(name, b)
}

/// Validates the writable fields of `body`. Collection fields of gifts are included as
/// `recipients` / `shared_with`.
fn parse_input(def: &EntityDef, body: &Rec) -> (Rec, Fields) {
    let mut changes = Rec::new();
    let mut errors = Fields::new();
    for (k, v) in body {
        if IGNORED_INPUT.contains(&k.as_str()) {
            continue;
        }
        if def.kind == EntityKind::Gift && (k == "recipients" || k == "shared_with") {
            let parsed = if k == "recipients" {
                parse_recipients(v)
            } else {
                parse_shared_with(v)
            };
            match parsed {
                Ok(a) => {
                    changes.insert(k.clone(), Value::Array(a));
                }
                Err(code) => {
                    errors.insert(k.clone(), code.to_string());
                }
            }
            continue;
        }
        match def.field(k) {
            None => {
                errors.insert(k.clone(), "forbidden_field".into());
            }
            Some(f) if f.readonly => {}
            Some(f) => match validate_field(f, v) {
                Ok(val) => {
                    changes.insert(k.clone(), val);
                }
                Err(code) => {
                    errors.insert(k.clone(), code.to_string());
                }
            },
        }
    }
    (changes, errors)
}

fn field_kind_ref(f: &Field) -> Option<&'static str> {
    match f.kind {
        Kind::Ref(t) => Some(t),
        _ => None,
    }
}

async fn ref_exists(conn: &mut SqliteConnection, table: &'static str, id: &str) -> AppResult<bool> {
    // `table` comes from the static descriptors only.
    let sql = if table == "photos" || table == "users" {
        format!("SELECT 1 FROM {table} WHERE id = ?1")
    } else {
        format!("SELECT 1 FROM {table} WHERE id = ?1 AND deleted_at IS NULL")
    };
    Ok(sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(id)
        .fetch_optional(conn)
        .await?
        .is_some())
}

async fn check_refs(
    conn: &mut SqliteConnection,
    def: &EntityDef,
    changes: &Rec,
    errors: &mut Fields,
) -> AppResult<()> {
    for (k, v) in changes {
        let Some(id) = v.as_str() else { continue };
        if let Some(f) = def.field(k)
            && let Some(table) = field_kind_ref(f)
            && !ref_exists(conn, table, id).await?
        {
            errors.insert(k.clone(), "unknown_reference".into());
        }
    }
    if def.kind == EntityKind::Gift {
        if let Some(Value::Array(rs)) = changes.get("recipients") {
            for r in rs {
                let pid = r["person_id"].as_str().unwrap_or_default();
                if !ref_exists(conn, "people", pid).await? {
                    errors.insert("recipients".into(), "unknown_reference".into());
                }
            }
        }
        if let Some(Value::Array(us)) = changes.get("shared_with") {
            for u in us {
                if !ref_exists(conn, "users", u.as_str().unwrap_or_default()).await? {
                    errors.insert("shared_with".into(), "unknown_reference".into());
                }
            }
        }
    }
    Ok(())
}

fn str_of<'a>(rec: &'a Rec, key: &str) -> Option<&'a str> {
    rec.get(key).and_then(Value::as_str)
}

fn int_of(rec: &Rec, key: &str) -> Option<i64> {
    rec.get(key).and_then(Value::as_i64)
}

/// Cross-field rules on the merged (post-change) record.
fn cross_validate(def: &EntityDef, merged: &Rec, errors: &mut Fields) {
    if def.kind != EntityKind::Gift {
        return;
    }
    let fin = GiftFinance {
        status: str_of(merged, "status").unwrap_or("idea"),
        payment_status: str_of(merged, "payment_status").unwrap_or("unpaid"),
        estimated_price: int_of(merged, "estimated_price"),
        actual_price: int_of(merged, "actual_price"),
        shipping_cost: int_of(merged, "shipping_cost"),
        refunded_amount: int_of(merged, "refunded_amount"),
    };
    let paid = money::gift_money(&fin).paid;
    if fin.refunded_amount.unwrap_or(0) > paid {
        errors.insert("refunded_amount".into(), "out_of_range".into());
    }
    let recipients = merged
        .get("recipients")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if str_of(merged, "split_mode") == Some("manual")
        && recipients.iter().any(|r| r["share_amount"].is_null())
    {
        errors.insert("recipients".into(), "required".into());
    }
    let shared_empty = merged
        .get("shared_with")
        .and_then(Value::as_array)
        .is_none_or(Vec::is_empty);
    if str_of(merged, "visibility") == Some("private") && !shared_empty {
        errors.insert("shared_with".into(), "invalid".into());
    }
}

/// Masked fields the viewer must not set: own person's budgets.
fn check_masked_writes(
    def: &EntityDef,
    viewer: &CurrentUser,
    own_person_id: Option<&str>,
    changes: &mut Rec,
    errors: &mut Fields,
) {
    let masked_field = match def.kind {
        EntityKind::Person => "default_budget",
        EntityKind::EventRecipient => "budget",
        _ => return,
    };
    let Some(person) = own_person_id else { return };
    if !privacy::is_own_person(viewer, person) {
        return;
    }
    match changes.get(masked_field) {
        Some(Value::Null) => {
            // Equals what the viewer sees (masked null): a no-op, never a clear.
            changes.remove(masked_field);
        }
        Some(_) => {
            errors.insert(masked_field.into(), "forbidden_field".into());
        }
        None => {}
    }
}

// ───────────────────────────── writing ─────────────────────────────

async fn write_recipients(
    conn: &mut SqliteConnection,
    gift_id: &str,
    recipients: &[Value],
) -> AppResult<()> {
    // Rows of soft-deleted people are kept on purpose: removing them could make the gift visible
    // to the user linked to that person (privacy rule 3).
    sqlx::query("DELETE FROM gift_recipients WHERE gift_id = ?1 AND person_id IN (SELECT id FROM people WHERE deleted_at IS NULL)")
        .bind(gift_id)
        .execute(&mut *conn)
        .await?;
    for r in recipients {
        sqlx::query(
            "INSERT INTO gift_recipients (gift_id, person_id, share_amount) VALUES (?1, ?2, ?3)",
        )
        .bind(gift_id)
        .bind(r["person_id"].as_str())
        .bind(r["share_amount"].as_i64())
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

async fn write_shares(
    conn: &mut SqliteConnection,
    gift_id: &str,
    owner_id: &str,
    users: &[Value],
) -> AppResult<()> {
    sqlx::query("DELETE FROM gift_shares WHERE gift_id = ?1")
        .bind(gift_id)
        .execute(&mut *conn)
        .await?;
    for u in users {
        let uid = u.as_str().unwrap_or_default();
        if uid == owner_id {
            continue;
        }
        sqlx::query("INSERT INTO gift_shares (gift_id, user_id) VALUES (?1, ?2)")
            .bind(gift_id)
            .bind(uid)
            .execute(&mut *conn)
            .await?;
    }
    Ok(())
}

async fn add_history(
    conn: &mut SqliteConnection,
    gift_id: &str,
    from: Option<&str>,
    to: &str,
    by: &str,
    at: &str,
) -> AppResult<()> {
    sqlx::query("INSERT INTO gift_status_history (id, gift_id, from_status, to_status, changed_by, changed_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)")
        .bind(new_id())
        .bind(gift_id)
        .bind(from)
        .bind(to)
        .bind(by)
        .bind(at)
        .execute(conn)
        .await?;
    Ok(())
}

fn validation(errors: Fields) -> AppError {
    AppError::Validation(errors)
}

pub async fn create(
    conn: &mut SqliteConnection,
    def: &EntityDef,
    viewer: &CurrentUser,
    body: &Rec,
) -> AppResult<Rec> {
    let id = match body.get("id") {
        None | Some(Value::Null) => new_id(),
        Some(Value::String(s)) if is_uuid(s) => s.clone(),
        Some(_) => return Err(AppError::validation("id", "invalid")),
    };
    if sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT 1 FROM {} WHERE id = ?1",
        def.table
    )))
    .bind(&id)
    .fetch_optional(&mut *conn)
    .await?
    .is_some()
    {
        return Err(AppError::Conflict(
            "A record with this id already exists".into(),
        ));
    }

    let (mut input, mut errors) = parse_input(def, body);

    // Event year defaults to the year of the date.
    if def.kind == EntityKind::Event
        && input.get("year").is_none_or(Value::is_null)
        && let Some(d) = input.get("date").and_then(Value::as_str)
    {
        let y = d[0..4].parse::<i64>().unwrap_or(0);
        match validate_field(def.field("year").expect("year field"), &Value::from(y)) {
            Ok(v) => {
                input.insert("year".into(), v);
            }
            Err(code) => {
                errors.insert("year".into(), code.to_string());
            }
        }
    }

    // Defaults and required checks.
    let mut full = Rec::new();
    for f in def.fields {
        if f.readonly {
            continue;
        }
        if let Some(v) = input.get(f.name) {
            full.insert(f.name.into(), v.clone());
        } else if let Some(d) = default_value(f) {
            full.insert(f.name.into(), d);
        } else if f.required {
            errors
                .entry(f.name.to_string())
                .or_insert_with(|| "required".into());
        } else {
            full.insert(f.name.into(), Value::Null);
        }
    }

    let own_person = match def.kind {
        EntityKind::EventRecipient => full
            .get("person_id")
            .and_then(Value::as_str)
            .map(str::to_string),
        _ => None,
    };
    check_masked_writes(def, viewer, own_person.as_deref(), &mut input, &mut errors);

    let mut recipients = Vec::new();
    let mut shared_with = Vec::new();
    if def.kind == EntityKind::Gift {
        recipients = input
            .get("recipients")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        shared_with = input
            .get("shared_with")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        full.insert("recipients".into(), Value::Array(recipients.clone()));
        full.insert("shared_with".into(), Value::Array(shared_with.clone()));
    }
    cross_validate(def, &full, &mut errors);
    check_refs(conn, def, &full, &mut errors).await?;
    if !errors.is_empty() {
        return Err(validation(errors));
    }

    if def.kind == EntityKind::EventRecipient {
        let dup = sqlx::query("SELECT 1 FROM event_recipients WHERE event_id = ?1 AND person_id = ?2 AND deleted_at IS NULL")
            .bind(str_of(&full, "event_id"))
            .bind(str_of(&full, "person_id"))
            .fetch_optional(&mut *conn)
            .await?;
        if dup.is_some() {
            return Err(AppError::Conflict(
                "The person is already a recipient of this event".into(),
            ));
        }
    }

    let now = now_ts();
    let seq = next_seq(conn).await?;
    let mut cols: Vec<&str> = vec!["id"];
    let mut binds: Vec<Bv> = vec![Bv::S(id.clone())];
    for f in def.fields {
        if f.readonly {
            continue;
        }
        cols.push(f.name);
        binds.push(to_bv(full.get(f.name).unwrap_or(&Value::Null)));
    }
    if let Some(c) = def.creator_col {
        cols.push(c);
        binds.push(Bv::S(viewer.id.clone()));
    }
    cols.extend(["version", "seq", "created_at", "updated_at"]);
    binds.extend([Bv::I(1), Bv::I(seq), Bv::S(now.clone()), Bv::S(now.clone())]);
    let placeholders: Vec<String> = (1..=cols.len()).map(|i| format!("?{i}")).collect();
    let sql = format!(
        "INSERT INTO {} ({}) VALUES ({})",
        def.table,
        cols.join(", "),
        placeholders.join(", ")
    );
    bind_all(sqlx::query(sqlx::AssertSqlSafe(sql)), &binds)
        .execute(&mut *conn)
        .await?;

    if def.kind == EntityKind::Gift {
        write_recipients(conn, &id, &recipients).await?;
        write_shares(conn, &id, &viewer.id, &shared_with).await?;
        add_history(
            conn,
            &id,
            None,
            str_of(&full, "status").unwrap_or("idea"),
            &viewer.id,
            &now,
        )
        .await?;
    }
    get(conn, def, viewer, &id).await
}

/// Updates `id`. `version`: optional optimistic precondition.
pub async fn update(
    conn: &mut SqliteConnection,
    def: &EntityDef,
    viewer: &CurrentUser,
    id: &str,
    body: &Rec,
    version: Option<i64>,
) -> AppResult<Rec> {
    let current = fetch_raw(conn, def, id)
        .await?
        .filter(|r| !is_deleted(r))
        .ok_or(AppError::NotFound)?;
    if def.kind == EntityKind::Gift && !privacy::is_visible(conn, viewer, id).await? {
        return Err(AppError::NotFound);
    }
    let cur_version = int_of(&current, "version").unwrap_or(0);
    if let Some(v) = version
        && v != cur_version
    {
        return Err(AppError::VersionConflict(Box::new(Value::Object(view(
            def, current, viewer,
        )))));
    }

    let (mut changes, mut errors) = parse_input(def, body);
    let is_owner =
        def.kind != EntityKind::Gift || str_of(&current, "owner_id") == Some(viewer.id.as_str());

    // Owner-only gift fields: echoing the viewer's own (masked) value is a no-op, anything else is forbidden.
    if !is_owner {
        let mut forbidden = Fields::new();
        for f in GIFT_OWNER_ONLY {
            if let Some(v) = changes.get(*f) {
                let seen = match *f {
                    "private_note" => Value::Null,
                    "shared_with" => Value::Array(Vec::new()),
                    other => current.get(other).cloned().unwrap_or(Value::Null),
                };
                if values_equal(f, v, &seen) {
                    changes.remove(*f);
                } else {
                    forbidden.insert((*f).to_string(), "forbidden_field".into());
                }
            }
        }
        if !forbidden.is_empty() {
            return Err(AppError::Forbidden(
                "Only the owner may change this field".into(),
                forbidden,
            ));
        }
    }
    let own_person = match def.kind {
        EntityKind::Person => str_of(&current, "id").map(str::to_string),
        EntityKind::EventRecipient => str_of(&current, "person_id").map(str::to_string),
        _ => None,
    };
    check_masked_writes(
        def,
        viewer,
        own_person.as_deref(),
        &mut changes,
        &mut errors,
    );

    // Drop unchanged values; reject changes of create-only fields.
    changes.retain(|k, v| current.get(k).is_none_or(|cur| !values_equal(k, cur, v)));
    for f in def.fields {
        if f.create_only && changes.contains_key(f.name) {
            errors.insert(f.name.into(), "invalid".into());
        }
    }
    if !errors.is_empty() {
        return Err(validation(errors));
    }
    if changes.is_empty() {
        return Ok(view(def, current, viewer));
    }

    let mut merged = current.clone();
    for (k, v) in &changes {
        merged.insert(k.clone(), v.clone());
    }
    let mut errors = Fields::new();
    if def.kind == EntityKind::Gift {
        // A visibility change to `private` drops explicit shares.
        if changes.get("visibility").and_then(Value::as_str) == Some("private")
            && !changes.contains_key("shared_with")
        {
            changes.insert("shared_with".into(), Value::Array(Vec::new()));
            merged.insert("shared_with".into(), Value::Array(Vec::new()));
        }
    }
    cross_validate(def, &merged, &mut errors);
    let mut ref_changes = changes.clone();
    ref_changes.retain(|_, v| !v.is_null());
    check_refs(conn, def, &ref_changes, &mut errors).await?;
    if !errors.is_empty() {
        return Err(validation(errors));
    }

    let now = now_ts();
    let seq = next_seq(conn).await?;
    let mut sets: Vec<String> = Vec::new();
    let mut binds: Vec<Bv> = Vec::new();
    for f in def.fields {
        if let Some(v) = changes.get(f.name) {
            binds.push(to_bv(v));
            sets.push(format!("{} = ?{}", f.name, binds.len()));
        }
    }
    binds.push(Bv::I(seq));
    sets.push(format!("seq = ?{}", binds.len()));
    binds.push(Bv::S(now.clone()));
    sets.push(format!("updated_at = ?{}", binds.len()));
    sets.push("version = version + 1".into());
    binds.push(Bv::S(id.to_string()));
    let sql = format!(
        "UPDATE {} SET {} WHERE id = ?{}",
        def.table,
        sets.join(", "),
        binds.len()
    );
    bind_all(sqlx::query(sqlx::AssertSqlSafe(sql)), &binds)
        .execute(&mut *conn)
        .await?;

    if def.kind == EntityKind::Gift {
        let owner = str_of(&current, "owner_id").unwrap_or_default().to_string();
        if let Some(Value::Array(rs)) = changes.get("recipients") {
            write_recipients(conn, id, rs).await?;
        }
        if let Some(Value::Array(us)) = changes.get("shared_with") {
            write_shares(conn, id, &owner, us).await?;
        }
        if let Some(Value::String(to)) = changes.get("status") {
            add_history(conn, id, str_of(&current, "status"), to, &viewer.id, &now).await?;
        }
        if !privacy::is_visible(conn, viewer, id).await? {
            // Only possible for non-owners (e.g. adding their own person as recipient): refuse.
            return Err(AppError::validation("recipients", "invalid"));
        }
    }
    get(conn, def, viewer, id).await
}

/// Soft delete with cascades (see docs/database.md).
pub async fn delete(
    conn: &mut SqliteConnection,
    def: &EntityDef,
    viewer: &CurrentUser,
    id: &str,
    version: Option<i64>,
) -> AppResult<()> {
    let current = fetch_raw(conn, def, id)
        .await?
        .filter(|r| !is_deleted(r))
        .ok_or(AppError::NotFound)?;
    if def.kind == EntityKind::Gift {
        if !privacy::is_visible(conn, viewer, id).await? {
            return Err(AppError::NotFound);
        }
        if str_of(&current, "owner_id") != Some(viewer.id.as_str()) {
            return Err(AppError::forbidden("Only the owner may delete a gift"));
        }
    }
    if let Some(v) = version
        && Some(v) != int_of(&current, "version")
    {
        return Err(AppError::VersionConflict(Box::new(Value::Object(view(
            def, current, viewer,
        )))));
    }
    let now = now_ts();
    let seq = next_seq(conn).await?;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "UPDATE {} SET deleted_at = ?1, updated_at = ?1, version = version + 1, seq = ?2 WHERE id = ?3",
        def.table
    )))
    .bind(&now)
    .bind(seq)
    .bind(id)
    .execute(&mut *conn)
    .await?;

    // Detach dependants; every touched record gets a version + seq bump so clients re-sync it.
    match def.kind {
        EntityKind::Event => {
            touch(conn, "UPDATE gifts SET event_id = NULL, version = version + 1, seq = ?2, updated_at = ?1 WHERE event_id = ?3 AND deleted_at IS NULL", &now, seq, id).await?;
            touch(conn, "UPDATE event_recipients SET deleted_at = ?1, version = version + 1, seq = ?2, updated_at = ?1 WHERE event_id = ?3 AND deleted_at IS NULL", &now, seq, id).await?;
        }
        EntityKind::Person => {
            touch(conn, "UPDATE event_recipients SET deleted_at = ?1, version = version + 1, seq = ?2, updated_at = ?1 WHERE person_id = ?3 AND deleted_at IS NULL", &now, seq, id).await?;
            touch(conn, "UPDATE events SET person_id = NULL, version = version + 1, seq = ?2, updated_at = ?1 WHERE person_id = ?3 AND deleted_at IS NULL", &now, seq, id).await?;
            // Recipient rows stay (privacy, see engine::write_recipients); gifts are re-synced.
            touch(conn, "UPDATE gifts SET version = version + 1, seq = ?2, updated_at = ?1 WHERE deleted_at IS NULL AND id IN (SELECT gift_id FROM gift_recipients WHERE person_id = ?3)", &now, seq, id).await?;
        }
        EntityKind::Season => {
            touch(conn, "UPDATE events SET season_id = NULL, version = version + 1, seq = ?2, updated_at = ?1 WHERE season_id = ?3 AND deleted_at IS NULL", &now, seq, id).await?;
        }
        EntityKind::Group => {
            touch(conn, "UPDATE people SET group_id = NULL, version = version + 1, seq = ?2, updated_at = ?1 WHERE group_id = ?3 AND deleted_at IS NULL", &now, seq, id).await?;
        }
        EntityKind::EventRecipient | EntityKind::Gift => {}
    }
    Ok(())
}

async fn touch(
    conn: &mut SqliteConnection,
    sql: &'static str,
    now: &str,
    seq: i64,
    id: &str,
) -> AppResult<()> {
    sqlx::query(sql)
        .bind(now)
        .bind(seq)
        .bind(id)
        .execute(conn)
        .await?;
    Ok(())
}
