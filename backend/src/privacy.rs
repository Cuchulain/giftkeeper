//! The single source of the gift visibility rule (docs/api.md "Privacy").
//!
//! A gift is visible to user `u` iff it is not deleted and
//!   1. `u` owns it, or
//!   2. `u` is listed in `gift_shares` for it (explicit share), or
//!   3. `visibility = 'shared'` and `u.person_id` is NULL or not among the gift's recipients.
//!
//! Every gift-derived query must start from [`VISIBLE_GIFTS_CTE`]. The CTE uses two
//! positional parameters that the caller MUST bind first: `?1` = viewer user id,
//! `?2` = viewer's linked person id (NULL when not linked). Roles grant nothing here.

use sqlx::SqliteConnection;

use crate::auth::CurrentUser;
use crate::error::AppResult;

pub const VISIBLE_GIFTS_CTE: &str = "visible_gifts AS (\
    SELECT g.* FROM gifts g WHERE g.deleted_at IS NULL AND (\
        g.owner_id = ?1 \
        OR EXISTS (SELECT 1 FROM gift_shares s WHERE s.gift_id = g.id AND s.user_id = ?1) \
        OR (g.visibility = 'shared' AND (?2 IS NULL OR NOT EXISTS (\
            SELECT 1 FROM gift_recipients r WHERE r.gift_id = g.id AND r.person_id = ?2)))\
    ))";

/// Prefixes `tail` with `WITH visible_gifts AS (...)`. Bind `?1`, `?2` first.
pub fn with_visible(tail: &str) -> String {
    format!("WITH {VISIBLE_GIFTS_CTE} {tail}")
}

pub async fn is_visible(
    conn: &mut SqliteConnection,
    viewer: &CurrentUser,
    gift_id: &str,
) -> AppResult<bool> {
    let sql = with_visible("SELECT 1 FROM visible_gifts WHERE id = ?3");
    let row = sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(&viewer.id)
        .bind(&viewer.person_id)
        .bind(gift_id)
        .fetch_optional(conn)
        .await?;
    Ok(row.is_some())
}

pub async fn visible_ids(
    conn: &mut SqliteConnection,
    viewer: &CurrentUser,
) -> AppResult<Vec<String>> {
    let sql = with_visible("SELECT id FROM visible_gifts ORDER BY id");
    Ok(sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .bind(&viewer.id)
        .bind(&viewer.person_id)
        .fetch_all(conn)
        .await?)
}

/// Is `person_id` the viewer's own linked person (whose budgets are masked)?
pub fn is_own_person(viewer: &CurrentUser, person_id: &str) -> bool {
    viewer.person_id.as_deref() == Some(person_id)
}
