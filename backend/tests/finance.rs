mod common;

use common::*;
use serde_json::{Value, json};

struct World {
    app: TestApp,
    admin: Session,
    season: String,
    e1: String,
    e2: String,
    e0: String,
    eva: String,
    adam: String,
    zoe: String,
    gifts: Vec<String>,
}

async fn world() -> World {
    let app = TestApp::new().await;
    let admin = app.setup_admin().await;
    let season = app
        .ok(
            "POST",
            "/api/seasons",
            &admin,
            Some(json!({ "name": "Vánoce 2026", "year": 2026, "budget": 2000000 })),
            201,
        )
        .await["id"]
        .as_str()
        .unwrap()
        .to_string();
    let e1 = app
        .make_event(
            &admin,
            "Yule",
            "2026-12-21",
            json!({ "season_id": season, "budget": 500000 }),
        )
        .await;
    let e2 = app
        .make_event(
            &admin,
            "Vánoce",
            "2026-12-24",
            json!({ "season_id": season, "budget": 100000 }),
        )
        .await;
    let e0 = app
        .make_event(&admin, "Yule 2025", "2025-12-21", json!({}))
        .await;
    let eva = app.make_person(&admin, "Eva").await;
    let adam = app.make_person(&admin, "Adam").await;
    let zoe = app.make_person(&admin, "Zoe").await;
    app.add_recipient(&admin, &e1, &eva, Some(200000)).await;
    app.add_recipient(&admin, &e1, &adam, None).await;
    app.add_recipient(&admin, &e2, &zoe, None).await;
    app.ok(
        "PUT",
        "/api/year-budgets/2026",
        &admin,
        Some(json!({ "budget": 1000000 })),
        200,
    )
    .await;

    let mut gifts = Vec::new();
    // G1: shared, equal split, odd amount → 5001 / 5000 (Adam first by name)
    gifts.push(app.make_gift(&admin, json!({ "title": "G1 shared", "event_id": e1, "actual_price": 10001, "status": "ordered", "payment_status": "paid", "category": "toys", "recipients": [{ "person_id": eva }, { "person_id": adam }] })).await);
    // G2: idea with estimate + shipping
    gifts.push(app.make_gift(&admin, json!({ "title": "G2 idea", "event_id": e1, "estimated_price": 3000, "shipping_cost": 500, "category": "toys", "recipients": [{ "person_id": eva }] })).await);
    // G3: cancelled after paying, partly refunded
    gifts.push(app.make_gift(&admin, json!({ "title": "G3 cancelled", "event_id": e1, "actual_price": 4000, "status": "cancelled", "payment_status": "paid", "refunded_amount": 1500, "category": "books", "recipients": [{ "person_id": eva }] })).await);
    // G4: fully returned
    gifts.push(app.make_gift(&admin, json!({ "title": "G4 returned", "event_id": e2, "actual_price": 8000, "status": "returned", "payment_status": "refunded", "refunded_amount": 8000, "recipients": [{ "person_id": zoe }] })).await);
    // G5: manual split 300 / 700
    gifts.push(app.make_gift(&admin, json!({ "title": "G5 manual", "event_id": e2, "estimated_price": 1000, "status": "wrapped", "split_mode": "manual", "recipients": [{ "person_id": adam, "share_amount": 300 }, { "person_id": zoe, "share_amount": 700 }] })).await);
    // G6: idea without event – never part of event/season/year totals
    gifts.push(app.make_gift(&admin, json!({ "title": "G6 floating", "estimated_price": 7777, "recipients": [{ "person_id": eva }] })).await);
    // G7: last year
    gifts.push(app.make_gift(&admin, json!({ "title": "G7 old", "event_id": e0, "actual_price": 20000, "status": "given", "payment_status": "paid", "recipients": [{ "person_id": eva }] })).await);
    let gifts = gifts
        .iter()
        .map(|g| g["id"].as_str().unwrap().to_string())
        .collect();
    World {
        app,
        admin,
        season,
        e1,
        e2,
        e0,
        eva,
        adam,
        zoe,
        gifts,
    }
}

fn money(
    planned: i64,
    committed: i64,
    paid: i64,
    refunded: i64,
    net_paid: i64,
    expected: i64,
) -> Value {
    json!({ "planned": planned, "committed": committed, "paid": paid, "refunded": refunded, "net_paid": net_paid, "expected": expected })
}

fn money_of(line: &Value) -> Value {
    let pick = |k: &str| line[k].clone();
    json!({ "planned": pick("planned"), "committed": pick("committed"), "paid": pick("paid"), "refunded": pick("refunded"), "net_paid": pick("net_paid"), "expected": pick("expected") })
}

#[tokio::test]
async fn budgets_per_event_season_year_and_person() {
    let w = world().await;
    let b = w.app.get("/api/budgets?year=2026", &w.admin).await.json();
    // year: G6 (no event) and G7 (2025) excluded; shared G1 counted once
    assert_eq!(
        money_of(&b["year"]),
        money(3500, 11001, 22001, 9500, 12501, 17001)
    );
    assert_eq!(
        (
            b["year"]["year"].as_i64(),
            b["year"]["budget"].as_i64(),
            b["year"]["remaining"].as_i64(),
            b["year"]["over_budget"].as_bool()
        ),
        (
            Some(2026),
            Some(1000000),
            Some(1000000 - 17001),
            Some(false)
        )
    );
    let seasons = b["seasons"].as_array().unwrap();
    assert_eq!(seasons.len(), 1);
    assert_eq!(
        money_of(&seasons[0]),
        money(3500, 11001, 22001, 9500, 12501, 17001)
    );
    assert_eq!(seasons[0]["season_id"], w.season.as_str());
    let events = b["events"].as_array().unwrap();
    assert_eq!(events.len(), 2, "only events of the year");
    let e1 = &events[0];
    assert_eq!(e1["event_id"], w.e1.as_str());
    // E1: G1 committed 10001 (paid), G2 planned 3500, G3 cancelled: only the net paid money 2500 counts
    assert_eq!(money_of(e1), money(3500, 10001, 14001, 1500, 12501, 16001));
    assert_eq!(
        (e1["budget"].as_i64(), e1["remaining"].as_i64()),
        (Some(500000), Some(500000 - 16001))
    );
    // E2: G4 returned and fully refunded → 0 expected; G5 wrapped 1000
    assert_eq!(money_of(&events[1]), money(0, 1000, 8000, 8000, 0, 1000));
    // per person within E1: allocated shares, Eva's budget from the recipient row
    let people = e1["people"].as_array().unwrap();
    let line = |pid: &str| {
        people
            .iter()
            .find(|p| p["person_id"] == pid)
            .unwrap()
            .clone()
    };
    assert_eq!(
        money_of(&line(&w.adam)),
        money(0, 5001, 5001, 0, 5001, 5001),
        "ties go to the first recipient (by name)"
    );
    assert_eq!(
        money_of(&line(&w.eva)),
        money(3500, 5000, 9000, 1500, 7500, 11000)
    );
    assert_eq!(line(&w.eva)["budget"], 200000);
    assert!(line(&w.adam)["budget"].is_null());
    // allocated parts add up to the whole (Adam + Eva = E1 total, shared gift not double counted)
    assert_eq!(
        line(&w.adam)["expected"].as_i64().unwrap() + line(&w.eva)["expected"].as_i64().unwrap(),
        e1["expected"].as_i64().unwrap()
    );
    // manual split: Adam 300 / Zoe 700 in E2
    let e2p = events[1]["people"].as_array().unwrap();
    let get = |pid: &str| {
        e2p.iter().find(|p| p["person_id"] == pid).unwrap()["expected"]
            .as_i64()
            .unwrap()
    };
    assert_eq!((get(&w.adam), get(&w.zoe)), (300, 700));

    let b25 = w.app.get("/api/budgets?year=2025", &w.admin).await.json();
    assert_eq!(
        money_of(&b25["year"]),
        money(0, 20000, 20000, 0, 20000, 20000)
    );
    assert!(b25["year"]["budget"].is_null() && b25["year"]["remaining"].is_null());
    assert_eq!(b25["events"][0]["event_id"], w.e0.as_str());
}

#[tokio::test]
async fn over_budget_flags() {
    let w = world().await;
    w.app
        .ok(
            "PUT",
            "/api/year-budgets/2026",
            &w.admin,
            Some(json!({ "budget": 17000 })),
            200,
        )
        .await;
    w.app
        .ok(
            "PATCH",
            &format!("/api/events/{}", w.e2),
            &w.admin,
            Some(json!({ "budget": 999 })),
            200,
        )
        .await;
    let b = w.app.get("/api/budgets?year=2026", &w.admin).await.json();
    assert_eq!(
        (
            b["year"]["over_budget"].as_bool(),
            b["year"]["remaining"].as_i64()
        ),
        (Some(true), Some(-1))
    );
    assert_eq!(b["events"][1]["over_budget"], true);
    assert_eq!(b["events"][0]["over_budget"], false);
    // exactly at budget is not over
    w.app
        .ok(
            "PUT",
            "/api/year-budgets/2026",
            &w.admin,
            Some(json!({ "budget": 17001 })),
            200,
        )
        .await;
    let b = w.app.get("/api/budgets?year=2026", &w.admin).await.json();
    assert_eq!(
        (
            b["year"]["over_budget"].as_bool(),
            b["year"]["remaining"].as_i64()
        ),
        (Some(false), Some(0))
    );
    // year budgets CRUD
    assert_eq!(
        w.app.get("/api/year-budgets", &w.admin).await.json(),
        json!([{ "year": 2026, "budget": 17001 }])
    );
    w.app
        .ok("DELETE", "/api/year-budgets/2026", &w.admin, None, 204)
        .await;
    assert_eq!(
        w.app.get("/api/year-budgets", &w.admin).await.json(),
        json!([])
    );
    assert_eq!(
        w.app
            .send(
                "PUT",
                "/api/year-budgets/1800",
                Some(&w.admin),
                Some(json!({ "budget": 1 }))
            )
            .await
            .status,
        422
    );
    assert_eq!(
        w.app
            .send(
                "PUT",
                "/api/year-budgets/2026",
                Some(&w.admin),
                Some(json!({ "budget": -1 }))
            )
            .await
            .status,
        422
    );
}

#[tokio::test]
async fn stats_by_year_category_person_status_month() {
    let w = world().await;
    let s = w.app.get("/api/stats?year=2026", &w.admin).await.json();
    let years = s["years"].as_array().unwrap();
    assert_eq!(
        years
            .iter()
            .map(|y| y["year"].as_i64().unwrap())
            .collect::<Vec<_>>(),
        vec![2025, 2026],
        "ascending"
    );
    assert_eq!(
        money_of(&years[0]["money"]),
        money(0, 20000, 20000, 0, 20000, 20000)
    );
    assert_eq!(
        (
            years[0]["gift_count"].as_i64(),
            years[0]["budget"].is_null()
        ),
        (Some(1), true)
    );
    assert_eq!(
        money_of(&years[1]["money"]),
        money(3500, 11001, 22001, 9500, 12501, 17001)
    );
    assert_eq!(
        (years[1]["gift_count"].as_i64(), years[1]["budget"].as_i64()),
        (Some(3), Some(1000000)),
        "cancelled and returned gifts are not counted"
    );

    let cats = s["by_category"].as_array().unwrap();
    let cat = |c: Option<&str>| {
        cats.iter()
            .find(|x| x["category"].as_str() == c)
            .unwrap()
            .clone()
    };
    assert_eq!(
        money_of(&cat(Some("toys"))["money"]),
        money(3500, 10001, 10001, 0, 10001, 13501)
    );
    assert_eq!(
        money_of(&cat(Some("books"))["money"]),
        money(0, 0, 4000, 1500, 2500, 2500)
    );
    assert_eq!(
        cat(None)["gift_count"],
        1,
        "G5 wrapped; G4 returned not counted"
    );
    assert!(
        cats.last().unwrap()["category"].is_null(),
        "uncategorised last"
    );

    let people = s["by_person"].as_array().unwrap();
    let exp = |pid: &str| {
        people.iter().find(|p| p["person_id"] == pid).unwrap()["money"]["expected"]
            .as_i64()
            .unwrap()
    };
    assert_eq!((exp(&w.eva), exp(&w.adam), exp(&w.zoe)), (11000, 5301, 700));
    let total: i64 = people
        .iter()
        .map(|p| p["money"]["expected"].as_i64().unwrap())
        .sum();
    assert_eq!(total, 17001, "allocation preserves the total");

    let st = s["by_status"].as_array().unwrap();
    let by = |name: &str| {
        st.iter()
            .find(|x| x["status"] == name)
            .map(|x| (x["count"].as_i64().unwrap(), x["total"].as_i64().unwrap()))
    };
    assert_eq!(by("ordered"), Some((1, 10001)));
    assert_eq!(
        by("idea"),
        Some((1, 3500)),
        "G6 has no event and is not part of the year"
    );
    assert_eq!(by("cancelled"), Some((1, 4000)));
    assert_eq!(by("returned"), Some((1, 8000)));
    assert_eq!(by("wrapped"), Some((1, 1000)));
    assert_eq!(by("given"), None);

    let months = s["by_month"].as_array().unwrap();
    assert_eq!(months.len(), 1);
    assert_eq!(months[0]["month"], "2026-12");
    assert_eq!(
        money_of(&months[0]["money"]),
        money(3500, 11001, 22001, 9500, 12501, 17001)
    );
    assert_eq!(
        w.app.get("/api/stats?year=1700", &w.admin).await.status,
        400
    );
}

#[tokio::test]
async fn season_overview_cells_and_totals() {
    let w = world().await;
    let o = w
        .app
        .get(&format!("/api/seasons/{}/overview", w.season), &w.admin)
        .await
        .json();
    assert_eq!(
        ids(&o["events"]),
        vec![w.e1.clone(), w.e2.clone()],
        "ordered by date"
    );
    let rows = o["rows"].as_array().unwrap();
    let row = |pid: &str| rows.iter().find(|r| r["person_id"] == pid).unwrap().clone();
    assert_eq!(
        rows.len(),
        3,
        "G6/G7 are outside the season; recipients + gift holders only"
    );
    // group order: all three have no group → sorted by name
    assert_eq!(
        rows.iter()
            .map(|r| r["person_id"].as_str().unwrap().to_string())
            .collect::<Vec<_>>(),
        vec![w.adam.clone(), w.eva.clone(), w.zoe.clone()]
    );
    let cell = |pid: &str, ev: &str| row(pid)["cells"][ev].clone();
    // Eva: assigned to E1 with G1 (ordered), G2 (idea) active, G3 cancelled
    let c = cell(&w.eva, &w.e1);
    assert_eq!(
        (
            c["state"].as_str(),
            c["assigned"].as_bool(),
            c["ready"].as_i64(),
            c["total"].as_i64(),
            c["spent"].as_i64(),
            c["budget"].as_i64()
        ),
        (
            Some("in_progress"),
            Some(true),
            Some(0),
            Some(2),
            Some(11000),
            Some(200000)
        )
    );
    assert_eq!(c["gift_ids"].as_array().unwrap().len(), 2);
    assert_eq!(cell(&w.eva, &w.e2)["state"], "not_assigned");
    assert_eq!(cell(&w.zoe, &w.e1)["state"], "not_assigned");
    // Zoe: assigned to E2, G4 returned (inactive) + G5 wrapped → done
    let c = cell(&w.zoe, &w.e2);
    assert_eq!(
        (
            c["state"].as_str(),
            c["ready"].as_i64(),
            c["total"].as_i64(),
            c["spent"].as_i64()
        ),
        (Some("done"), Some(1), Some(1), Some(700))
    );
    // Adam: G5 without being assigned to E2 still shows up
    let c = cell(&w.adam, &w.e2);
    assert_eq!(
        (
            c["state"].as_str(),
            c["assigned"].as_bool(),
            c["spent"].as_i64()
        ),
        (Some("done"), Some(false), Some(300))
    );
    assert_eq!(row(&w.eva)["total"], 11000);
    assert_eq!(row(&w.adam)["total"], 5301);
    assert_eq!(row(&w.zoe)["total"], 700);
    assert_eq!(row(&w.eva)["is_self"], false);
    // totals
    assert_eq!(
        money_of(&o["totals"][&w.e1]),
        money(3500, 10001, 14001, 1500, 12501, 16001)
    );
    assert_eq!(o["totals"][&w.e1]["budget"], 500000);
    assert_eq!(
        money_of(&o["season_total"]),
        money(3500, 11001, 22001, 9500, 12501, 17001)
    );
    assert_eq!(o["season_total"]["budget"], 2000000);
    // an assigned person without gifts → no_gifts
    let extra = w.app.make_person(&w.admin, "Nina").await;
    w.app.add_recipient(&w.admin, &w.e2, &extra, None).await;
    let o = w
        .app
        .get(&format!("/api/seasons/{}/overview", w.season), &w.admin)
        .await
        .json();
    let nina = o["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["person_id"] == extra.as_str())
        .unwrap()
        .clone();
    assert_eq!(nina["cells"][&w.e2]["state"], "no_gifts");
    assert_eq!(nina["cells"][&w.e1]["state"], "not_assigned");
    assert_eq!(
        w.app
            .get(
                &format!("/api/seasons/{}/overview", giftkeeper::util::new_id()),
                &w.admin
            )
            .await
            .status,
        404
    );
}

#[tokio::test]
async fn person_summary_allocates_shared_gifts() {
    let w = world().await;
    let s = w
        .app
        .get(&format!("/api/people/{}/summary", w.eva), &w.admin)
        .await
        .json();
    assert_eq!(s["person"]["name"], "Eva");
    let years = s["by_year"].as_array().unwrap();
    assert_eq!(
        years
            .iter()
            .map(|y| y["year"].as_i64().unwrap())
            .collect::<Vec<_>>(),
        vec![2026, 2025]
    );
    assert_eq!(years[0]["gifts"].as_array().unwrap().len(), 3);
    assert_eq!(
        money_of(&years[0]["money"]),
        money(3500, 5000, 9000, 1500, 7500, 11000)
    );
    assert_eq!(
        money_of(&years[1]["money"]),
        money(0, 20000, 20000, 0, 20000, 20000)
    );
    assert_eq!(s["no_year"].as_array().unwrap().len(), 1);
    assert_eq!(s["no_year"][0]["title"], "G6 floating");
    assert_eq!(
        money_of(&s["total"]),
        money(3500, 25000, 29000, 1500, 27500, 31000)
    );
    assert_eq!(
        w.app
            .get(
                &format!("/api/people/{}/summary", giftkeeper::util::new_id()),
                &w.admin
            )
            .await
            .status,
        404
    );
    let _ = &w.gifts;
}

#[tokio::test]
async fn dashboard_lists_and_alerts() {
    let app = TestApp::new().await;
    let admin = app.setup_admin().await;
    let t = today();
    let year = i64::from(t.year());
    let d = |days: i64| {
        t.checked_add(jiff::Span::new().days(days))
            .unwrap()
            .to_string()
    };
    let season = app
        .ok(
            "POST",
            "/api/seasons",
            &admin,
            Some(json!({ "name": "S", "year": year, "budget": 1000 })),
            201,
        )
        .await["id"]
        .as_str()
        .unwrap()
        .to_string();
    let ea = app
        .make_event(
            &admin,
            "A soon",
            &d(3),
            json!({ "year": year, "season_id": season, "budget": 5000 }),
        )
        .await;
    let eb = app
        .make_event(&admin, "B later", &d(10), json!({ "year": year }))
        .await;
    let past = app
        .make_event(&admin, "Past", &d(-5), json!({ "year": year }))
        .await;
    let done = app
        .make_event(
            &admin,
            "Done",
            &d(4),
            json!({ "year": year, "status": "completed" }),
        )
        .await;
    let (eva, adam, zoe) = (
        app.make_person(&admin, "Eva").await,
        app.make_person(&admin, "Adam").await,
        app.make_person(&admin, "Zoe").await,
    );
    for p in [&eva, &adam, &zoe] {
        app.add_recipient(&admin, &ea, p, None).await;
    }
    app.add_recipient(&admin, &eb, &eva, Some(100)).await;
    let idea = app.make_gift(&admin, json!({ "title": "Idea", "event_id": ea, "estimated_price": 3000, "recipients": [{ "person_id": eva }] })).await;
    let ordered = app.make_gift(&admin, json!({ "title": "Ordered", "event_id": ea, "actual_price": 4000, "status": "ordered", "expected_delivery_at": d(-1), "recipients": [{ "person_id": adam }] })).await;
    let delivered = app.make_gift(&admin, json!({ "title": "Delivered", "event_id": ea, "actual_price": 100, "status": "delivered", "recipients": [{ "person_id": adam }] })).await;
    let wrapped = app.make_gift(&admin, json!({ "title": "Wrapped", "event_id": ea, "actual_price": 100, "status": "wrapped", "recipients": [{ "person_id": zoe }] })).await;
    let shipping = app.make_gift(&admin, json!({ "title": "Shipping", "event_id": eb, "actual_price": 100, "status": "shipping", "expected_delivery_at": d(2), "recipients": [{ "person_id": eva }] })).await;
    app.make_gift(&admin, json!({ "title": "Past gift", "event_id": past, "estimated_price": 1, "recipients": [{ "person_id": eva }] })).await;
    app.make_gift(&admin, json!({ "title": "Done gift", "event_id": done, "status": "delivered", "recipients": [{ "person_id": eva }] })).await;

    let dash = app.get("/api/dashboard", &admin).await.json();
    assert_eq!(dash["today"], t.to_string());
    let up = dash["upcoming_events"].as_array().unwrap();
    assert_eq!(
        up.iter()
            .map(|u| u["event"]["id"].as_str().unwrap().to_string())
            .collect::<Vec<_>>(),
        vec![ea.clone(), eb.clone()]
    );
    assert_eq!(
        (up[0]["days_until"].as_i64(), up[1]["days_until"].as_i64()),
        (Some(3), Some(10))
    );
    assert_eq!(
        (
            up[0]["gifts_total"].as_i64(),
            up[0]["gifts_ready"].as_i64(),
            up[0]["recipients_total"].as_i64(),
            up[0]["recipients_without_gift"].as_i64()
        ),
        (Some(4), Some(1), Some(3), Some(0))
    );
    assert_eq!(
        (
            up[1]["gifts_total"].as_i64(),
            up[1]["recipients_without_gift"].as_i64()
        ),
        (Some(1), Some(0))
    );
    assert_eq!(money_of(&up[0]["money"]), money(3000, 4200, 0, 0, 0, 7200));
    assert_eq!(dash["season"]["season"]["id"], season.as_str());
    assert_eq!(dash["season"]["money"]["expected"], 7200);
    assert_eq!(dash["year"]["year"], year);
    assert!(dash["year"]["money"]["expected"].as_i64().unwrap() >= 7300);
    let refs = |k: &str| -> Vec<String> { ids(&dash[k]) };
    assert_eq!(
        refs("to_buy"),
        vec![idea["id"].as_str().unwrap().to_string()]
    );
    let mut pending = refs("pending_orders");
    pending.sort();
    let mut expect = vec![
        ordered["id"].as_str().unwrap().to_string(),
        shipping["id"].as_str().unwrap().to_string(),
    ];
    expect.sort();
    assert_eq!(pending, expect);
    assert_eq!(
        refs("overdue"),
        vec![ordered["id"].as_str().unwrap().to_string()]
    );
    assert_eq!(
        refs("to_wrap"),
        vec![delivered["id"].as_str().unwrap().to_string()],
        "gifts of completed events stay out"
    );
    assert_eq!(
        refs("ready_to_give"),
        vec![wrapped["id"].as_str().unwrap().to_string()]
    );
    assert_eq!(dash["to_buy"][0]["recipient_ids"], json!([eva]));
    assert_eq!(dash["to_buy"][0]["total"], 3000);
    // event budget 5000 < 7200 expected → over budget; season budget 1000 too
    let ob = dash["over_budget"].as_array().unwrap();
    assert!(
        ob.iter().any(|o| o["scope"] == "event"
            && o["id"] == ea.as_str()
            && o["budget"] == 5000
            && o["expected"] == 7200),
        "{ob:?}"
    );
    assert!(
        ob.iter()
            .any(|o| o["scope"] == "season" && o["budget"] == 1000)
    );
    assert!(
        !ob.iter().any(|o| o["scope"] == "person"
            && o["id"] == eva.as_str()
            && o["event_id"] == eb.as_str()),
        "exactly at budget is not over"
    );
    // a person without any gift in an upcoming event
    let nina = app.make_person(&admin, "Nina").await;
    app.add_recipient(&admin, &eb, &nina, None).await;
    let dash = app.get("/api/dashboard", &admin).await.json();
    assert_eq!(
        dash["people_without_gift"],
        json!([{ "event_id": eb, "person_id": nina }])
    );
}
