//! Privacy-filtered read models (dashboard, season overview, person summary, stats, budgets).
//!
//! Everything is computed in Rust from the gifts returned by
//! [`engine::select_visible_gifts`] (the only gift source), so finance logic lives in
//! `money.rs` and visibility in `privacy.rs`.

use std::collections::{BTreeMap, HashMap, HashSet};

use jiff::civil::Date;
use serde_json::{Map, Value, json};
use sqlx::SqliteConnection;

use crate::auth::CurrentUser;
use crate::db::timezone_name;
use crate::entities::defs::{EVENT, EVENT_RECIPIENT, GIFT_STATUSES, GROUP, PERSON, SEASON};
use crate::entities::engine::{self, Rec, select_visible_gifts};
use crate::error::{AppError, AppResult};
use crate::giftquery::{finance_of, rec_int, rec_str, recipients_of};
use crate::money::{
    self, BudgetLine, Money, allocate_money, budget_line, gift_money, gift_weights,
    is_active_status, is_ready_status,
};
use crate::util::today_in;

/// One visible gift with its precomputed finance.
pub struct G<'a> {
    pub rec: &'a Rec,
    pub id: &'a str,
    pub event_id: Option<&'a str>,
    pub status: &'a str,
    pub active: bool,
    pub money: Money,
    pub total: i64,
    pub recips: Vec<(String, Option<i64>)>,
    pub weights: Vec<i64>,
}

impl<'a> G<'a> {
    pub fn new(rec: &'a Rec) -> G<'a> {
        let fin = finance_of(rec);
        let recips = recipients_of(rec);
        let shares: Vec<Option<i64>> = recips.iter().map(|r| r.1).collect();
        G {
            rec,
            id: rec_str(rec, "id").unwrap_or_default(),
            event_id: rec_str(rec, "event_id"),
            status: fin.status,
            active: is_active_status(fin.status),
            money: gift_money(&fin),
            total: money::gift_total(&fin),
            weights: gift_weights(rec_str(rec, "split_mode").unwrap_or("equal"), &shares),
            recips,
        }
    }

    /// Per-person allocation of this gift's money (recipient order).
    pub fn alloc(&self) -> Vec<(&str, Money)> {
        let parts = allocate_money(&self.money, self.active, &self.weights);
        self.recips
            .iter()
            .map(|r| r.0.as_str())
            .zip(parts)
            .collect()
    }

    pub fn person_money(&self, person_id: &str) -> Option<Money> {
        self.alloc()
            .into_iter()
            .find(|(p, _)| *p == person_id)
            .map(|(_, m)| m)
    }

    pub fn has_recipient(&self, person_id: &str) -> bool {
        self.recips.iter().any(|r| r.0 == person_id)
    }
}

pub fn sum<'a, 'b>(gifts: impl IntoIterator<Item = &'b G<'a>>) -> Money
where
    'a: 'b,
{
    let mut m = Money::default();
    for g in gifts {
        m += g.money;
    }
    m
}

pub struct Data {
    pub today: Date,
    pub gifts: Vec<Rec>,
    pub events: Vec<Rec>,
    pub people: Vec<Rec>,
    pub seasons: Vec<Rec>,
    pub groups: Vec<Rec>,
    pub recipients: Vec<Rec>,
    pub year_budgets: BTreeMap<i64, i64>,
    pub viewer_person: Option<String>,
}

impl Data {
    pub async fn load(conn: &mut SqliteConnection, viewer: &CurrentUser) -> AppResult<Data> {
        let tz = timezone_name(conn).await?;
        let gifts = select_visible_gifts(conn, viewer, "1 = 1", &[]).await?;
        let events = engine::list(conn, &EVENT, viewer, true).await?;
        let people = engine::list(conn, &PERSON, viewer, true).await?;
        let seasons = engine::list(conn, &SEASON, viewer, true).await?;
        let groups = engine::list(conn, &GROUP, viewer, true).await?;
        let recipients = engine::list(conn, &EVENT_RECIPIENT, viewer, true).await?;
        let rows: Vec<(i64, i64)> = sqlx::query_as("SELECT year, budget FROM year_budgets")
            .fetch_all(&mut *conn)
            .await?;
        Ok(Data {
            today: today_in(&tz),
            gifts,
            events,
            people,
            seasons,
            groups,
            recipients,
            year_budgets: rows.into_iter().collect(),
            viewer_person: viewer.person_id.clone(),
        })
    }

    pub fn event(&self, id: &str) -> Option<&Rec> {
        self.events.iter().find(|e| rec_str(e, "id") == Some(id))
    }
    pub fn person(&self, id: &str) -> Option<&Rec> {
        self.people.iter().find(|e| rec_str(e, "id") == Some(id))
    }
    fn event_year(&self, g: &G) -> Option<i64> {
        g.event_id
            .and_then(|id| self.event(id))
            .and_then(|e| rec_int(e, "year"))
    }
    fn event_season(&self, g: &G) -> Option<String> {
        g.event_id
            .and_then(|id| self.event(id))
            .and_then(|e| rec_str(e, "season_id"))
            .map(str::to_string)
    }
    fn is_self(&self, person_id: &str) -> bool {
        self.viewer_person.as_deref() == Some(person_id)
    }
    /// Live recipients of an event whose person is live.
    fn event_recipients(&self, event_id: &str) -> Vec<&Rec> {
        self.recipients
            .iter()
            .filter(|r| {
                rec_str(r, "event_id") == Some(event_id)
                    && rec_str(r, "person_id").is_some_and(|p| self.person(p).is_some())
            })
            .collect()
    }
    /// Budget of a person within an event: the recipient budget, else the person's default.
    /// Both are already masked for the viewer's own person.
    fn person_budget(&self, event_id: &str, person_id: &str) -> Option<i64> {
        let own = self
            .recipients
            .iter()
            .find(|r| {
                rec_str(r, "event_id") == Some(event_id)
                    && rec_str(r, "person_id") == Some(person_id)
            })
            .and_then(|r| rec_int(r, "budget"));
        own.or_else(|| {
            self.person(person_id)
                .and_then(|p| rec_int(p, "default_budget"))
        })
    }
}

fn obj(v: Value) -> Map<String, Value> {
    match v {
        Value::Object(m) => m,
        _ => Map::new(),
    }
}

fn line_json(line: &BudgetLine, extra: Value) -> Value {
    let mut m = obj(serde_json::to_value(line).unwrap_or(Value::Null));
    m.extend(obj(extra));
    Value::Object(m)
}

fn ts(r: &Rec) -> Value {
    Value::Object(r.clone())
}

fn gift_ref(g: &G) -> Value {
    json!({
        "id": g.id,
        "title": rec_str(g.rec, "title").unwrap_or_default(),
        "status": g.status,
        "event_id": g.event_id,
        "recipient_ids": g.recips.iter().map(|r| r.0.clone()).collect::<Vec<_>>(),
        "expected_delivery_at": rec_str(g.rec, "expected_delivery_at"),
        "total": g.total,
    })
}

fn parse_date(s: &str) -> Option<Date> {
    s.parse::<Date>().ok()
}

pub fn dashboard(d: &Data) -> Value {
    let gifts: Vec<G> = d.gifts.iter().map(G::new).collect();
    let today = d.today;
    let today_s = today.to_string();
    let yesterday = today.yesterday().map(|y| y.to_string()).unwrap_or_default();

    let mut upcoming: Vec<&Rec> = d
        .events
        .iter()
        .filter(|e| {
            rec_str(e, "status") == Some("active")
                && rec_str(e, "date").is_some_and(|dt| dt >= yesterday.as_str())
        })
        .collect();
    upcoming.sort_by(|a, b| {
        (
            rec_str(a, "date"),
            rec_str(a, "name").map(str::to_lowercase),
            rec_str(a, "id"),
        )
            .cmp(&(
                rec_str(b, "date"),
                rec_str(b, "name").map(str::to_lowercase),
                rec_str(b, "id"),
            ))
    });
    upcoming.truncate(6);
    let upcoming_ids: HashSet<&str> = upcoming.iter().filter_map(|e| rec_str(e, "id")).collect();

    let mut over_budget: Vec<Value> = Vec::new();
    let mut people_without_gift: Vec<Value> = Vec::new();
    let mut upcoming_json = Vec::new();
    for e in &upcoming {
        let eid = rec_str(e, "id").unwrap_or_default();
        let egifts: Vec<&G> = gifts.iter().filter(|g| g.event_id == Some(eid)).collect();
        let active: Vec<&&G> = egifts.iter().filter(|g| g.active).collect();
        let recipients = d.event_recipients(eid);
        let mut without = 0;
        for r in &recipients {
            let pid = rec_str(r, "person_id").unwrap_or_default();
            if d.is_self(pid) {
                continue;
            }
            if !active.iter().any(|g| g.has_recipient(pid)) {
                without += 1;
                people_without_gift.push(json!({ "event_id": eid, "person_id": pid }));
            }
        }
        let money = sum(egifts.iter().copied());
        let line = budget_line(money, rec_int(e, "budget"));
        if let Some(b) = line.budget
            && line.over_budget
        {
            over_budget.push(json!({ "scope": "event", "id": eid, "event_id": eid, "budget": b, "expected": money.expected }));
        }
        // People lines for the upcoming event.
        for r in &recipients {
            let pid = rec_str(r, "person_id").unwrap_or_default();
            if let Some(b) = d.person_budget(eid, pid) {
                let spent: i64 = egifts
                    .iter()
                    .filter_map(|g| g.person_money(pid))
                    .map(|m| m.expected)
                    .sum();
                if spent > b {
                    over_budget.push(json!({ "scope": "person", "id": pid, "event_id": eid, "budget": b, "expected": spent }));
                }
            }
        }
        let days_until = rec_str(e, "date")
            .and_then(parse_date)
            .map_or(0, |dt| i64::from((dt - today).get_days()));
        upcoming_json.push(json!({
            "event": ts(e),
            "days_until": days_until,
            "gifts_total": active.len(),
            "gifts_ready": active.iter().filter(|g| is_ready_status(g.status)).count(),
            "recipients_total": recipients.len(),
            "recipients_without_gift": without,
            "money": line_json(&line, json!({})),
        }));
    }

    let season = upcoming
        .iter()
        .filter_map(|e| rec_str(e, "season_id"))
        .find_map(|sid| d.seasons.iter().find(|s| rec_str(s, "id") == Some(sid)))
        .map(|s| {
            let sid = rec_str(s, "id").unwrap_or_default();
            let m = sum(gifts
                .iter()
                .filter(|g| d.event_season(g).as_deref() == Some(sid)));
            let line = budget_line(m, rec_int(s, "budget"));
            if let (Some(b), true) = (line.budget, line.over_budget) {
                over_budget.push(
                    json!({ "scope": "season", "id": sid, "budget": b, "expected": m.expected }),
                );
            }
            json!({ "season": ts(s), "money": line_json(&line, json!({})) })
        })
        .unwrap_or(Value::Null);

    let year = i64::from(today.year());
    let ym = sum(gifts.iter().filter(|g| d.event_year(g) == Some(year)));
    let yline = budget_line(ym, d.year_budgets.get(&year).copied());
    if let (Some(b), true) = (yline.budget, yline.over_budget) {
        over_budget.push(json!({ "scope": "year", "id": year.to_string(), "budget": b, "expected": ym.expected }));
    }

    // Gifts of events that are no longer relevant (completed/archived) stay out of the alert lists.
    let event_active = |g: &&G| {
        g.event_id.is_none_or(|id| {
            d.event(id)
                .is_some_and(|e| rec_str(e, "status") == Some("active"))
        })
    };
    let refs = |pred: &dyn Fn(&G) -> bool| -> Vec<Value> {
        gifts
            .iter()
            .filter(|g| event_active(g) && pred(g))
            .map(gift_ref)
            .collect()
    };
    let to_buy: Vec<Value> = gifts
        .iter()
        .filter(|g| {
            matches!(g.status, "idea" | "selected")
                && g.event_id.is_some_and(|id| upcoming_ids.contains(id))
        })
        .map(gift_ref)
        .collect();
    json!({
        "today": today_s,
        "upcoming_events": upcoming_json,
        "season": season,
        "year": { "year": year, "money": line_json(&yline, json!({})) },
        "people_without_gift": people_without_gift,
        "to_buy": to_buy,
        "pending_orders": refs(&|g| matches!(g.status, "ordered" | "shipping")),
        "overdue": refs(&|g| matches!(g.status, "ordered" | "shipping") && rec_str(g.rec, "expected_delivery_at").is_some_and(|e| e < today_s.as_str())),
        "to_wrap": refs(&|g| g.status == "delivered"),
        "ready_to_give": refs(&|g| g.status == "wrapped"),
        "over_budget": over_budget,
    })
}

pub fn season_overview(d: &Data, season_id: &str) -> AppResult<Value> {
    let season = d
        .seasons
        .iter()
        .find(|s| rec_str(s, "id") == Some(season_id))
        .ok_or(AppError::NotFound)?;
    let mut events: Vec<&Rec> = d
        .events
        .iter()
        .filter(|e| rec_str(e, "season_id") == Some(season_id))
        .collect();
    events.sort_by(|a, b| {
        (rec_str(a, "date"), rec_str(a, "id")).cmp(&(rec_str(b, "date"), rec_str(b, "id")))
    });
    let event_ids: Vec<&str> = events.iter().filter_map(|e| rec_str(e, "id")).collect();
    let gifts: Vec<G> = d
        .gifts
        .iter()
        .map(G::new)
        .filter(|g| g.event_id.is_some_and(|id| event_ids.contains(&id)))
        .collect();

    let mut person_ids: Vec<String> = Vec::new();
    let mut seen = HashSet::new();
    for eid in &event_ids {
        for r in d.event_recipients(eid) {
            let pid = rec_str(r, "person_id").unwrap_or_default().to_string();
            if seen.insert(pid.clone()) {
                person_ids.push(pid);
            }
        }
    }
    for g in &gifts {
        for (pid, _) in &g.recips {
            if d.person(pid).is_some() && seen.insert(pid.clone()) {
                person_ids.push(pid.clone());
            }
        }
    }
    let group_order: HashMap<&str, i64> = d
        .groups
        .iter()
        .filter_map(|g| Some((rec_str(g, "id")?, rec_int(g, "sort_order").unwrap_or(0))))
        .collect();
    person_ids.sort_by_key(|pid| {
        let p = d.person(pid);
        let order = p
            .and_then(|p| rec_str(p, "group_id"))
            .and_then(|g| group_order.get(g).copied())
            .unwrap_or(i64::MAX);
        (
            order,
            p.and_then(|p| rec_str(p, "name"))
                .unwrap_or_default()
                .to_lowercase(),
            pid.clone(),
        )
    });

    let mut rows = Vec::new();
    for pid in &person_ids {
        let is_self = d.is_self(pid);
        let mut cells = Map::new();
        let mut total = 0i64;
        for e in &events {
            let eid = rec_str(e, "id").unwrap_or_default();
            let assigned = d
                .event_recipients(eid)
                .iter()
                .any(|r| rec_str(r, "person_id") == Some(pid.as_str()));
            let mine: Vec<&G> = gifts
                .iter()
                .filter(|g| g.event_id == Some(eid) && g.has_recipient(pid))
                .collect();
            let spent: i64 = mine
                .iter()
                .filter_map(|g| g.person_money(pid))
                .map(|m| m.expected)
                .sum();
            total += spent;
            let active: Vec<&&G> = mine.iter().filter(|g| g.active).collect();
            let ready = active.iter().filter(|g| is_ready_status(g.status)).count();
            let state = if is_self {
                "self"
            } else if !assigned && mine.is_empty() {
                "not_assigned"
            } else if assigned && active.is_empty() {
                "no_gifts"
            } else if !active.is_empty() && ready == active.len() {
                "done"
            } else if active.is_empty() {
                // Not assigned and only cancelled gifts: nothing to do.
                "no_gifts"
            } else {
                "in_progress"
            };
            cells.insert(
                eid.to_string(),
                json!({
                    "state": state, "assigned": assigned, "ready": ready, "total": active.len(), "spent": spent,
                    "budget": d.person_budget(eid, pid),
                    "gift_ids": active.iter().map(|g| g.id).collect::<Vec<_>>(),
                }),
            );
        }
        rows.push(json!({ "person_id": pid, "is_self": is_self, "cells": cells, "total": total }));
    }

    let mut totals = Map::new();
    for e in &events {
        let eid = rec_str(e, "id").unwrap_or_default();
        let m = sum(gifts.iter().filter(|g| g.event_id == Some(eid)));
        totals.insert(
            eid.to_string(),
            line_json(&budget_line(m, rec_int(e, "budget")), json!({})),
        );
    }
    let season_total = line_json(
        &budget_line(sum(gifts.iter()), rec_int(season, "budget")),
        json!({}),
    );
    Ok(json!({
        "season": ts(season),
        "events": events.iter().map(|e| ts(e)).collect::<Vec<_>>(),
        "rows": rows,
        "totals": totals,
        "season_total": season_total,
    }))
}

pub fn person_summary(d: &Data, person_id: &str) -> AppResult<Value> {
    let person = d.person(person_id).ok_or(AppError::NotFound)?;
    let gifts: Vec<G> = d
        .gifts
        .iter()
        .map(G::new)
        .filter(|g| g.has_recipient(person_id))
        .collect();
    let mut by_year: BTreeMap<i64, Vec<&G>> = BTreeMap::new();
    let mut no_year: Vec<&G> = Vec::new();
    for g in &gifts {
        match d.event_year(g) {
            Some(y) => by_year.entry(y).or_default().push(g),
            None => no_year.push(g),
        }
    }
    let mut total = Money::default();
    let mut years = Vec::new();
    for (year, list) in by_year.iter().rev() {
        let mut m = Money::default();
        for g in list {
            if let Some(pm) = g.person_money(person_id) {
                m += pm;
            }
        }
        total += m;
        years.push(json!({ "year": year, "gifts": list.iter().map(|g| ts(g.rec)).collect::<Vec<_>>(), "money": m }));
    }
    Ok(json!({
        "person": ts(person),
        "by_year": years,
        "no_year": no_year.iter().map(|g| ts(g.rec)).collect::<Vec<_>>(),
        "total": total,
    }))
}

pub fn stats(d: &Data, year: Option<i64>) -> Value {
    let gifts: Vec<G> = d.gifts.iter().map(G::new).collect();
    let year = year.unwrap_or_else(|| i64::from(d.today.year()));
    let mut years: BTreeMap<i64, (Money, usize)> = BTreeMap::new();
    for g in &gifts {
        if let Some(y) = d.event_year(g) {
            let e = years.entry(y).or_default();
            e.0 += g.money;
            e.1 += usize::from(g.active);
        }
    }
    for y in d.year_budgets.keys() {
        years.entry(*y).or_default();
    }
    let years_json: Vec<Value> = years
        .iter()
        .map(|(y, (m, c))| json!({ "year": y, "budget": d.year_budgets.get(y), "money": m, "gift_count": c }))
        .collect();

    let this_year: Vec<&G> = gifts
        .iter()
        .filter(|g| d.event_year(g) == Some(year))
        .collect();

    let mut by_category: BTreeMap<Option<String>, (Money, usize)> = BTreeMap::new();
    for g in &this_year {
        let e = by_category
            .entry(rec_str(g.rec, "category").map(str::to_string))
            .or_default();
        e.0 += g.money;
        e.1 += usize::from(g.active);
    }
    // Named categories alphabetically, uncategorised last.
    let mut cats: Vec<_> = by_category.into_iter().collect();
    cats.sort_by(|a, b| match (&a.0, &b.0) {
        (None, None) => std::cmp::Ordering::Equal,
        (None, _) => std::cmp::Ordering::Greater,
        (_, None) => std::cmp::Ordering::Less,
        (Some(x), Some(y)) => x.to_lowercase().cmp(&y.to_lowercase()),
    });
    let by_category: Vec<Value> = cats
        .into_iter()
        .map(|(c, (m, n))| json!({ "category": c, "money": m, "gift_count": n }))
        .collect();

    let mut by_person: HashMap<String, (Money, usize)> = HashMap::new();
    for g in &this_year {
        for (pid, m) in g.alloc() {
            let e = by_person.entry(pid.to_string()).or_default();
            e.0 += m;
            e.1 += usize::from(g.active);
        }
    }
    let mut by_person: Vec<(String, (Money, usize))> = by_person.into_iter().collect();
    by_person.sort_by(|a, b| b.1.0.expected.cmp(&a.1.0.expected).then(a.0.cmp(&b.0)));
    let by_person: Vec<Value> = by_person
        .into_iter()
        .map(|(p, (m, n))| json!({ "person_id": p, "money": m, "gift_count": n }))
        .collect();

    let by_status: Vec<Value> = GIFT_STATUSES
        .iter()
        .filter_map(|s| {
            let of: Vec<&&G> = this_year.iter().filter(|g| g.status == *s).collect();
            (!of.is_empty()).then(|| json!({ "status": s, "count": of.len(), "total": of.iter().map(|g| g.total).sum::<i64>() }))
        })
        .collect();

    let mut by_month: BTreeMap<String, Money> = BTreeMap::new();
    for g in &this_year {
        if let Some(date) = g
            .event_id
            .and_then(|id| d.event(id))
            .and_then(|e| rec_str(e, "date"))
        {
            *by_month.entry(date[0..7].to_string()).or_default() += g.money;
        }
    }
    let by_month: Vec<Value> = by_month
        .into_iter()
        .map(|(m, money)| json!({ "month": m, "money": money }))
        .collect();

    json!({ "years": years_json, "by_category": by_category, "by_person": by_person, "by_status": by_status, "by_month": by_month })
}

pub fn budgets(d: &Data, year: Option<i64>) -> Value {
    let gifts: Vec<G> = d.gifts.iter().map(G::new).collect();
    let year = year.unwrap_or_else(|| i64::from(d.today.year()));
    let ym = sum(gifts.iter().filter(|g| d.event_year(g) == Some(year)));
    let year_line = line_json(
        &budget_line(ym, d.year_budgets.get(&year).copied()),
        json!({ "year": year }),
    );

    let seasons: Vec<Value> = d
        .seasons
        .iter()
        .filter(|s| rec_int(s, "year") == Some(year))
        .map(|s| {
            let sid = rec_str(s, "id").unwrap_or_default();
            let m = sum(gifts
                .iter()
                .filter(|g| d.event_season(g).as_deref() == Some(sid)));
            line_json(
                &budget_line(m, rec_int(s, "budget")),
                json!({ "season_id": sid }),
            )
        })
        .collect();

    let mut events: Vec<&Rec> = d
        .events
        .iter()
        .filter(|e| rec_int(e, "year") == Some(year))
        .collect();
    events.sort_by(|a, b| {
        (rec_str(a, "date"), rec_str(a, "id")).cmp(&(rec_str(b, "date"), rec_str(b, "id")))
    });
    let events: Vec<Value> = events
        .into_iter()
        .map(|e| {
            let eid = rec_str(e, "id").unwrap_or_default();
            let egifts: Vec<&G> = gifts.iter().filter(|g| g.event_id == Some(eid)).collect();
            let mut pids: Vec<String> = d
                .event_recipients(eid)
                .iter()
                .filter_map(|r| rec_str(r, "person_id").map(str::to_string))
                .collect();
            for g in &egifts {
                for (pid, _) in &g.recips {
                    if d.person(pid).is_some() && !pids.contains(pid) {
                        pids.push(pid.clone());
                    }
                }
            }
            let people: Vec<Value> = pids
                .iter()
                .map(|pid| {
                    let mut m = Money::default();
                    for g in &egifts {
                        if let Some(pm) = g.person_money(pid) {
                            m += pm;
                        }
                    }
                    line_json(
                        &budget_line(m, d.person_budget(eid, pid)),
                        json!({ "person_id": pid }),
                    )
                })
                .collect();
            line_json(
                &budget_line(sum(egifts.iter().copied()), rec_int(e, "budget")),
                json!({ "event_id": eid, "people": people }),
            )
        })
        .collect();
    json!({ "year": year_line, "seasons": seasons, "events": events })
}
