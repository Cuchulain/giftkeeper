//! Gift search / filter / sort over the privacy-filtered gift set (`GET /api/gifts`, CSV export).
//!
//! Visibility is enforced by [`engine::select_visible_gifts`]; everything here only narrows
//! and orders the already visible rows. Sorting is done in Rust over a fixed enum, so no SQL
//! identifiers are ever built from user input.

use std::cmp::Ordering;
use std::collections::HashMap;

use serde_json::Value;
use sqlx::SqliteConnection;

use crate::auth::CurrentUser;
use crate::entities::defs::{EVENT, PERSON};
use crate::entities::engine::{Rec, select_raw, select_visible_gifts};
use crate::error::{AppError, AppResult};
use crate::money::{self, GiftFinance};

pub fn rec_str<'a>(r: &'a Rec, k: &str) -> Option<&'a str> {
    r.get(k).and_then(Value::as_str)
}

pub fn rec_int(r: &Rec, k: &str) -> Option<i64> {
    r.get(k).and_then(Value::as_i64)
}

pub fn finance_of(g: &Rec) -> GiftFinance<'_> {
    GiftFinance {
        status: rec_str(g, "status").unwrap_or("idea"),
        payment_status: rec_str(g, "payment_status").unwrap_or("unpaid"),
        estimated_price: rec_int(g, "estimated_price"),
        actual_price: rec_int(g, "actual_price"),
        shipping_cost: rec_int(g, "shipping_cost"),
        refunded_amount: rec_int(g, "refunded_amount"),
    }
}

/// (person id, share) pairs of a gift record, in recipient order.
pub fn recipients_of(g: &Rec) -> Vec<(String, Option<i64>)> {
    g.get("recipients")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .map(|r| {
                    (
                        r["person_id"].as_str().unwrap_or_default().to_string(),
                        r["share_amount"].as_i64(),
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

fn flag(params: &HashMap<String, String>, key: &str) -> AppResult<bool> {
    match params.get(key).map(String::as_str) {
        None | Some("") => Ok(false),
        Some("true" | "1") => Ok(true),
        Some("false" | "0") => Ok(false),
        Some(_) => Err(AppError::bad_request(format!(
            "Query parameter '{key}' must be true or false"
        ))),
    }
}

fn int_param(params: &HashMap<String, String>, key: &str) -> AppResult<Option<i64>> {
    match params.get(key).filter(|v| !v.is_empty()) {
        None => Ok(None),
        Some(v) => v.parse().map(Some).map_err(|_| {
            AppError::bad_request(format!("Query parameter '{key}' must be an integer"))
        }),
    }
}

fn list_param(params: &HashMap<String, String>, key: &str) -> Option<Vec<String>> {
    params
        .get(key)
        .filter(|v| !v.is_empty())
        .map(|v| v.split(',').map(|s| s.trim().to_string()).collect())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SortKey {
    Title,
    Price,
    Status,
    Priority,
    CreatedAt,
    UpdatedAt,
    EventDate,
    ExpectedDelivery,
}

/// Czech collation key: primary order a b c č d e f g h ch i j k l m n o p q r ř s š t u v w x y z ž,
/// accents on vowels and ď ť ň are secondary (tie-break on the plain lower-case text).
pub fn collation_key(s: &str) -> (Vec<u32>, String) {
    const ORDER: [&str; 31] = [
        "a", "b", "c", "č", "d", "e", "f", "g", "h", "ch", "i", "j", "k", "l", "m", "n", "o", "p",
        "q", "r", "ř", "s", "š", "t", "u", "v", "w", "x", "y", "z", "ž",
    ];
    let lower = s.to_lowercase();
    let folded: String = lower
        .chars()
        .map(|c| match c {
            'á' => 'a',
            'é' | 'ě' => 'e',
            'í' => 'i',
            'ó' => 'o',
            'ú' | 'ů' => 'u',
            'ý' => 'y',
            'ď' => 'd',
            'ť' => 't',
            'ň' => 'n',
            other => other,
        })
        .collect();
    let chars: Vec<char> = folded.chars().collect();
    let mut key = Vec::with_capacity(chars.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == 'c' && chars.get(i + 1) == Some(&'h') {
            key.push(0x1000 + 9);
            i += 2;
            continue;
        }
        let c = chars[i].to_string();
        key.push(
            ORDER
                .iter()
                .position(|x| *x == c)
                .map_or(chars[i] as u32, |p| 0x1000 + p as u32),
        );
        i += 1;
    }
    (key, lower)
}

fn status_rank(s: &str) -> usize {
    crate::entities::defs::GIFT_STATUSES
        .iter()
        .position(|x| *x == s)
        .unwrap_or(usize::MAX)
}

fn priority_rank(s: &str) -> usize {
    crate::entities::defs::PRIORITIES
        .iter()
        .position(|x| *x == s)
        .unwrap_or(0)
}

fn cmp_opt<T: Ord>(a: &Option<T>, b: &Option<T>, desc: bool) -> Ordering {
    match (a, b) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(x), Some(y)) => {
            if desc {
                y.cmp(x)
            } else {
                x.cmp(y)
            }
        }
    }
}

/// Runs the gift query for `viewer`.
pub async fn query(
    conn: &mut SqliteConnection,
    viewer: &CurrentUser,
    params: &HashMap<String, String>,
) -> AppResult<Vec<Rec>> {
    let sort = match params.get("sort").map(String::as_str) {
        None | Some("") | Some("updated_at") => SortKey::UpdatedAt,
        Some("title") => SortKey::Title,
        Some("price") => SortKey::Price,
        Some("status") => SortKey::Status,
        Some("priority") => SortKey::Priority,
        Some("created_at") => SortKey::CreatedAt,
        Some("event_date") => SortKey::EventDate,
        Some("expected_delivery_at") => SortKey::ExpectedDelivery,
        Some(other) => {
            return Err(AppError::bad_request(format!(
                "Unknown sort column '{other}'"
            )));
        }
    };
    let desc = match params.get("order").map(String::as_str) {
        None | Some("") => sort == SortKey::UpdatedAt,
        Some("asc") => false,
        Some("desc") => true,
        Some(other) => return Err(AppError::bad_request(format!("Unknown order '{other}'"))),
    };
    let year = int_param(params, "year")?;
    let min_price = int_param(params, "min_price")?;
    let max_price = int_param(params, "max_price")?;
    let statuses = list_param(params, "status");
    let priorities = list_param(params, "priority");
    let (unpaid, unwrapped, undelivered, ideas) = (
        flag(params, "unpaid")?,
        flag(params, "unwrapped")?,
        flag(params, "undelivered")?,
        flag(params, "ideas")?,
    );
    let q = params
        .get("q")
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty());
    let season_id = params.get("season_id").filter(|v| !v.is_empty());
    let event_id = params.get("event_id").filter(|v| !v.is_empty());
    let person_id = params.get("person_id").filter(|v| !v.is_empty());
    let group_id = params.get("group_id").filter(|v| !v.is_empty());

    let gifts = select_visible_gifts(conn, viewer, "1 = 1", &[]).await?;
    let events: HashMap<String, Rec> = select_raw(conn, &EVENT, "t.deleted_at IS NULL", &[])
        .await?
        .into_iter()
        .filter_map(|e| Some((rec_str(&e, "id")?.to_string(), e)))
        .collect();
    let people: HashMap<String, Rec> = select_raw(conn, &PERSON, "t.deleted_at IS NULL", &[])
        .await?
        .into_iter()
        .filter_map(|p| Some((rec_str(&p, "id")?.to_string(), p)))
        .collect();

    let mut out: Vec<Rec> = gifts
        .into_iter()
        .filter(|g| {
            let ev = rec_str(g, "event_id").and_then(|id| events.get(id));
            let recips = recipients_of(g);
            let status = rec_str(g, "status").unwrap_or("idea");
            let total = money::gift_total(&finance_of(g));
            if let Some(y) = year
                && ev.and_then(|e| rec_int(e, "year")) != Some(y)
            {
                return false;
            }
            if let Some(s) = season_id
                && ev.and_then(|e| rec_str(e, "season_id")) != Some(s.as_str())
            {
                return false;
            }
            if let Some(e) = event_id {
                let gid = rec_str(g, "event_id");
                if e == "none" {
                    if gid.is_some() {
                        return false;
                    }
                } else if gid != Some(e.as_str()) {
                    return false;
                }
            }
            if let Some(p) = person_id
                && !recips.iter().any(|(pid, _)| pid == p)
            {
                return false;
            }
            if let Some(gr) = group_id
                && !recips.iter().any(|(pid, _)| {
                    people.get(pid).and_then(|p| rec_str(p, "group_id")) == Some(gr.as_str())
                })
            {
                return false;
            }
            if statuses
                .as_ref()
                .is_some_and(|l| !l.iter().any(|s| s == status))
            {
                return false;
            }
            if priorities
                .as_ref()
                .is_some_and(|l| !l.iter().any(|s| Some(s.as_str()) == rec_str(g, "priority")))
            {
                return false;
            }
            if min_price.is_some_and(|m| total < m) || max_price.is_some_and(|m| total > m) {
                return false;
            }
            if unpaid
                && !(rec_str(g, "payment_status") == Some("unpaid")
                    && money::is_active_status(status))
            {
                return false;
            }
            if unwrapped && !matches!(status, "selected" | "ordered" | "shipping" | "delivered") {
                return false;
            }
            if undelivered && !matches!(status, "ordered" | "shipping") {
                return false;
            }
            if ideas && status != "idea" {
                return false;
            }
            if let Some(needle) = &q {
                let mut hay: Vec<String> =
                    ["title", "description", "store", "category", "private_note"]
                        .iter()
                        .filter_map(|k| rec_str(g, k).map(str::to_lowercase))
                        .collect();
                for (pid, _) in &recips {
                    if let Some(p) = people.get(pid) {
                        hay.extend(
                            ["name", "nickname"]
                                .iter()
                                .filter_map(|k| rec_str(p, k).map(str::to_lowercase)),
                        );
                    }
                }
                if !hay.iter().any(|h| h.contains(needle.as_str())) {
                    return false;
                }
            }
            true
        })
        .collect();

    out.sort_by(|a, b| {
        let ord = match sort {
            SortKey::Title => {
                let (x, y) = (
                    collation_key(rec_str(a, "title").unwrap_or_default()),
                    collation_key(rec_str(b, "title").unwrap_or_default()),
                );
                if desc { y.cmp(&x) } else { x.cmp(&y) }
            }
            SortKey::Price => {
                let (x, y) = (
                    money::gift_total(&finance_of(a)),
                    money::gift_total(&finance_of(b)),
                );
                if desc { y.cmp(&x) } else { x.cmp(&y) }
            }
            SortKey::Status => {
                let (x, y) = (
                    status_rank(rec_str(a, "status").unwrap_or("")),
                    status_rank(rec_str(b, "status").unwrap_or("")),
                );
                if desc { y.cmp(&x) } else { x.cmp(&y) }
            }
            SortKey::Priority => {
                let (x, y) = (
                    priority_rank(rec_str(a, "priority").unwrap_or("")),
                    priority_rank(rec_str(b, "priority").unwrap_or("")),
                );
                if desc { y.cmp(&x) } else { x.cmp(&y) }
            }
            SortKey::CreatedAt => {
                let (x, y) = (rec_str(a, "created_at"), rec_str(b, "created_at"));
                if desc { y.cmp(&x) } else { x.cmp(&y) }
            }
            SortKey::UpdatedAt => {
                let (x, y) = (rec_str(a, "updated_at"), rec_str(b, "updated_at"));
                if desc { y.cmp(&x) } else { x.cmp(&y) }
            }
            SortKey::EventDate => {
                let date = |g: &Rec| {
                    rec_str(g, "event_id")
                        .and_then(|id| events.get(id))
                        .and_then(|e| rec_str(e, "date"))
                        .map(str::to_string)
                };
                cmp_opt(&date(a), &date(b), desc)
            }
            SortKey::ExpectedDelivery => cmp_opt(
                &rec_str(a, "expected_delivery_at").map(str::to_string),
                &rec_str(b, "expected_delivery_at").map(str::to_string),
                desc,
            ),
        };
        ord.then_with(|| rec_str(a, "id").cmp(&rec_str(b, "id")))
    });
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::collation_key;

    #[test]
    fn czech_collation() {
        let mut v = vec![
            "Šál",
            "Zebra",
            "Čokoláda",
            "chleba",
            "Cukr",
            "Hrnek",
            "Ďábel",
            "Dárek",
            "Řepa",
            "Rum",
            "Žába",
            "ábel",
            "Abel",
        ];
        v.sort_by_key(|s| collation_key(s));
        assert_eq!(
            v,
            vec![
                "Abel",
                "ábel",
                "Cukr",
                "Čokoláda",
                "Ďábel",
                "Dárek",
                "Hrnek",
                "chleba",
                "Rum",
                "Řepa",
                "Šál",
                "Zebra",
                "Žába"
            ]
        );
    }
}
