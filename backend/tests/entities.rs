mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::{Value, json};

async fn app_admin() -> (TestApp, Session) {
    let app = TestApp::new().await;
    let admin = app.setup_admin().await;
    (app, admin)
}

fn fields(r: &Resp) -> Value {
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.text());
    assert_eq!(r.json()["error"], "validation");
    r.json()["fields"].clone()
}

#[tokio::test]
async fn groups_crud() {
    let (app, admin) = app_admin().await;
    let list = app.get("/api/groups", &admin).await.json();
    assert_eq!(list.as_array().unwrap().len(), 3);
    assert_eq!(list[0]["builtin"], "family");
    let g = app
        .ok(
            "POST",
            "/api/groups",
            &admin,
            Some(json!({ "name": " Kolegové ", "sort_order": 9 })),
            201,
        )
        .await;
    assert_eq!(
        (
            g["name"].as_str().unwrap(),
            g["version"].as_i64().unwrap(),
            g["builtin"].is_null()
        ),
        ("Kolegové", 1, true)
    );
    assert!(
        g.get("seq").is_none() && g.get("deleted_at").is_none(),
        "internal bookkeeping is never exposed"
    );
    let id = g["id"].as_str().unwrap();
    let p = app
        .ok(
            "PATCH",
            &format!("/api/groups/{id}"),
            &admin,
            Some(json!({ "version": 1, "name": "Práce" })),
            200,
        )
        .await;
    assert_eq!(
        (p["name"].as_str().unwrap(), p["version"].as_i64().unwrap()),
        ("Práce", 2)
    );
    assert!(p.get("seq").is_none());
    // builtin is read-only, silently ignored
    let p = app
        .ok(
            "PATCH",
            &format!("/api/groups/{id}"),
            &admin,
            Some(json!({ "builtin": "family", "sort_order": 3 })),
            200,
        )
        .await;
    assert!(p["builtin"].is_null());
    assert_eq!(
        fields(&app.post("/api/groups", &admin, json!({})).await)["name"],
        "required"
    );
    assert_eq!(
        fields(
            &app.post("/api/groups", &admin, json!({ "name": "x", "colour": 1 }))
                .await
        )["colour"],
        "forbidden_field"
    );
    assert_eq!(
        fields(
            &app.post("/api/groups", &admin, json!({ "name": "x".repeat(201) }))
                .await
        )["name"],
        "too_long"
    );
    app.ok("DELETE", &format!("/api/groups/{id}"), &admin, None, 204)
        .await;
    assert_eq!(
        app.get(&format!("/api/groups/{id}"), &admin).await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        app.delete(&format!("/api/groups/{id}"), &admin)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn people_crud_validation_and_archive() {
    let (app, admin) = app_admin().await;
    let p = app
        .ok(
            "POST",
            "/api/people",
            &admin,
            Some(json!({ "name": "Eva Nováková", "nickname": "Evička", "birth_date": "--06-15", "name_day": "--05-06", "group_id": "00000000-0000-4000-8000-000000000001",
                         "default_budget": 150000, "avatar_color": "#aabbcc", "interests": "knihy", "notes": "  ", "archived": false })),
            201,
        )
        .await;
    assert_eq!(
        (
            p["default_budget"].as_i64(),
            p["notes"].is_null(),
            p["created_by"].as_str().unwrap()
        ),
        (Some(150000), true, admin.id().as_str())
    );
    let id = p["id"].as_str().unwrap().to_string();

    for (body, field, code) in [
        (
            json!({ "name": "A", "birth_date": "2020-02-30" }),
            "birth_date",
            "invalid",
        ),
        (
            json!({ "name": "A", "name_day": "05-06" }),
            "name_day",
            "invalid",
        ),
        (
            json!({ "name": "A", "avatar_color": "red" }),
            "avatar_color",
            "invalid",
        ),
        (
            json!({ "name": "A", "default_budget": -5 }),
            "default_budget",
            "out_of_range",
        ),
        (
            json!({ "name": "A", "default_budget": 12.5 }),
            "default_budget",
            "invalid",
        ),
        (
            json!({ "name": "A", "group_id": "00000000-0000-4000-8000-0000000000ff" }),
            "group_id",
            "unknown_reference",
        ),
        (
            json!({ "name": "A", "photo_id": "00000000-0000-4000-8000-0000000000ff" }),
            "photo_id",
            "unknown_reference",
        ),
        (
            json!({ "name": "A", "notes": "x".repeat(10_001) }),
            "notes",
            "too_long",
        ),
        (
            json!({ "name": "A", "archived": "yes" }),
            "archived",
            "invalid",
        ),
        (json!({ "name": "" }), "name", "required"),
    ] {
        let r = app.post("/api/people", &admin, body).await;
        assert_eq!(fields(&r)[field], code, "{field}");
    }

    // stale version → 409 with the current record
    app.ok(
        "PATCH",
        &format!("/api/people/{id}"),
        &admin,
        Some(json!({ "version": 1, "name": "Eva N." })),
        200,
    )
    .await;
    let stale = app
        .patch(
            &format!("/api/people/{id}"),
            &admin,
            json!({ "version": 1, "name": "Other" }),
        )
        .await;
    assert_eq!(stale.status, StatusCode::CONFLICT);
    let body = stale.json();
    assert_eq!(
        (
            body["error"].as_str().unwrap(),
            body["record"]["name"].as_str().unwrap(),
            body["record"]["version"].as_i64().unwrap()
        ),
        ("version_conflict", "Eva N.", 2)
    );
    // null clears, omitted keeps
    let p = app
        .ok(
            "PATCH",
            &format!("/api/people/{id}"),
            &admin,
            Some(json!({ "version": 2, "nickname": null })),
            200,
        )
        .await;
    assert!(p["nickname"].is_null());
    assert_eq!(p["interests"], "knihy");
    // no-op patch does not bump the version
    let same = app
        .ok(
            "PATCH",
            &format!("/api/people/{id}"),
            &admin,
            Some(json!({ "version": 3, "interests": "knihy" })),
            200,
        )
        .await;
    assert_eq!(same["version"], 3);
    // unknown field
    assert_eq!(
        fields(
            &app.patch(&format!("/api/people/{id}"), &admin, json!({ "shoe": 1 }))
                .await
        )["shoe"],
        "forbidden_field"
    );
    // server-managed fields are ignored
    let p = app.ok("PATCH", &format!("/api/people/{id}"), &admin, Some(json!({ "seq": 9999, "created_by": "x", "id": "ignored", "created_at": "x", "nickname": "E" })), 200).await;
    assert_eq!(
        (p["id"].as_str().unwrap(), p["nickname"].as_str().unwrap()),
        (id.as_str(), "E")
    );
    assert!(p.get("seq").is_none());

    // archive hides from the default list
    app.ok(
        "PATCH",
        &format!("/api/people/{id}"),
        &admin,
        Some(json!({ "archived": true })),
        200,
    )
    .await;
    assert!(
        app.get("/api/people", &admin)
            .await
            .json()
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        app.get("/api/people?include_archived=true", &admin)
            .await
            .json()
            .as_array()
            .unwrap()
            .len(),
        1
    );
    // POST with an existing id conflicts; a fresh client id is honoured
    assert_eq!(
        app.post("/api/people", &admin, json!({ "id": id, "name": "Dup" }))
            .await
            .status,
        StatusCode::CONFLICT
    );
    let cid = giftkeeper::util::new_id();
    let c = app
        .ok(
            "POST",
            "/api/people",
            &admin,
            Some(json!({ "id": cid, "name": "Client id" })),
            201,
        )
        .await;
    assert_eq!(c["id"], cid.as_str());
    assert_eq!(
        fields(
            &app.post(
                "/api/people",
                &admin,
                json!({ "id": "not-a-uuid", "name": "x" })
            )
            .await
        )["id"],
        "invalid"
    );
}

#[tokio::test]
async fn seasons_and_events_crud() {
    let (app, admin) = app_admin().await;
    assert_eq!(
        fields(
            &app.post("/api/seasons", &admin, json!({ "name": "Vánoce" }))
                .await
        )["year"],
        "required"
    );
    assert_eq!(
        fields(
            &app.post("/api/seasons", &admin, json!({ "name": "V", "year": 1800 }))
                .await
        )["year"],
        "out_of_range"
    );
    let s = app
        .ok(
            "POST",
            "/api/seasons",
            &admin,
            Some(json!({ "name": "Vánoce 2026", "year": 2026, "budget": 3000000 })),
            201,
        )
        .await;
    let sid = s["id"].as_str().unwrap().to_string();

    // year defaults to the year of the date
    let e = app.ok("POST", "/api/events", &admin, Some(json!({ "name": "Yule", "kind": "yule", "date": "2026-12-21", "icon": "sun-snow", "color": "#b08d3c", "recurring": true, "season_id": sid })), 201).await;
    assert_eq!(
        (
            e["year"].as_i64(),
            e["status"].as_str(),
            e["season_id"].as_str()
        ),
        (Some(2026), Some("active"), Some(sid.as_str()))
    );
    let d = app
        .ok(
            "POST",
            "/api/events",
            &admin,
            Some(json!({ "name": "Default" , "date": "2026-02-01" })),
            201,
        )
        .await;
    assert_eq!(
        (
            d["kind"].as_str(),
            d["icon"].as_str(),
            d["color"].as_str(),
            d["recurring"].as_bool()
        ),
        (Some("custom"), Some("gift"), Some("#2f5d50"), Some(false))
    );

    for (body, field, code) in [
        (json!({ "name": "E" }), "date", "required"),
        (
            json!({ "name": "E", "date": "2026-02-30" }),
            "date",
            "invalid",
        ),
        (
            json!({ "name": "E", "date": "2026-02-01", "kind": "party" }),
            "kind",
            "invalid",
        ),
        (
            json!({ "name": "E", "date": "2026-02-01", "icon": "skull" }),
            "icon",
            "invalid",
        ),
        (
            json!({ "name": "E", "date": "2026-02-01", "color": "#12" }),
            "color",
            "invalid",
        ),
        (
            json!({ "name": "E", "date": "2026-02-01", "status": "done" }),
            "status",
            "invalid",
        ),
        (
            json!({ "name": "E", "date": "2026-02-01", "season_id": "00000000-0000-4000-8000-0000000000ff" }),
            "season_id",
            "unknown_reference",
        ),
        (
            json!({ "name": "E", "date": "2026-02-01", "person_id": "00000000-0000-4000-8000-0000000000ff" }),
            "person_id",
            "unknown_reference",
        ),
        (
            json!({ "name": "E", "date": "2026-02-01", "year": 2300 }),
            "year",
            "out_of_range",
        ),
        (
            json!({ "name": "E", "date": "2026-02-01", "budget": -1 }),
            "budget",
            "out_of_range",
        ),
    ] {
        assert_eq!(
            fields(&app.post("/api/events", &admin, body).await)[field],
            code,
            "{field}"
        );
    }
    let id = e["id"].as_str().unwrap();
    let u = app.ok("PATCH", &format!("/api/events/{id}"), &admin, Some(json!({ "version": 1, "status": "completed", "budget": 500000, "date": "2026-12-22" })), 200).await;
    assert_eq!(
        (
            u["status"].as_str(),
            u["budget"].as_i64(),
            u["date"].as_str()
        ),
        (Some("completed"), Some(500000), Some("2026-12-22"))
    );
    assert_eq!(
        app.get("/api/events", &admin)
            .await
            .json()
            .as_array()
            .unwrap()
            .len(),
        2
    );
    // deleting a season detaches its events (re-synced with a version bump)
    app.ok("DELETE", &format!("/api/seasons/{sid}"), &admin, None, 204)
        .await;
    let u = app.get(&format!("/api/events/{id}"), &admin).await.json();
    assert!(u["season_id"].is_null());
    assert_eq!(u["version"], 3);
}

#[tokio::test]
async fn event_recipients_unique_and_masked_budget_rules() {
    let (app, admin) = app_admin().await;
    let ev = app
        .make_event(&admin, "Yule", "2026-12-21", json!({}))
        .await;
    let eva = app.make_person(&admin, "Eva").await;
    let rec = app.add_recipient(&admin, &ev, &eva, Some(100000)).await;
    assert_eq!(rec["budget"], 100000);
    assert_eq!(
        app.post(
            "/api/event-recipients",
            &admin,
            json!({ "event_id": ev, "person_id": eva })
        )
        .await
        .status,
        StatusCode::CONFLICT
    );
    assert_eq!(
        fields(
            &app.post("/api/event-recipients", &admin, json!({ "event_id": ev }))
                .await
        )["person_id"],
        "required"
    );
    assert_eq!(
        fields(
            &app.post(
                "/api/event-recipients",
                &admin,
                json!({ "event_id": giftkeeper::util::new_id(), "person_id": eva })
            )
            .await
        )["event_id"],
        "unknown_reference"
    );
    let id = rec["id"].as_str().unwrap();
    // event_id / person_id are immutable
    let other = app.make_person(&admin, "Adam").await;
    assert_eq!(
        fields(
            &app.patch(
                &format!("/api/event-recipients/{id}"),
                &admin,
                json!({ "person_id": other })
            )
            .await
        )["person_id"],
        "invalid"
    );
    let u = app
        .ok(
            "PATCH",
            &format!("/api/event-recipients/{id}"),
            &admin,
            Some(json!({ "version": 1, "budget": 250000, "person_id": eva })),
            200,
        )
        .await;
    assert_eq!(u["budget"], 250000);
    // delete → tombstone, can be re-created
    app.ok(
        "DELETE",
        &format!("/api/event-recipients/{id}"),
        &admin,
        None,
        204,
    )
    .await;
    assert_eq!(
        app.add_recipient(&admin, &ev, &eva, None).await["version"],
        1
    );
    // person deletion removes recipients; event deletion too
    app.ok("DELETE", &format!("/api/people/{eva}"), &admin, None, 204)
        .await;
    assert!(
        app.get("/api/event-recipients", &admin)
            .await
            .json()
            .as_array()
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn gift_crud_validation_and_embedded_recipients() {
    let (app, admin) = app_admin().await;
    let ev = app
        .make_event(&admin, "Yule", "2026-12-21", json!({}))
        .await;
    let zoe = app.make_person(&admin, "Zoe").await;
    let adam = app.make_person(&admin, "Adam").await;
    let g = app
        .make_gift(
            &admin,
            json!({ "title": "  Lego  ", "event_id": ev, "estimated_price": 129900, "url": "https://example.com/lego", "priority": "high",
                    "recipients": [{ "person_id": zoe }, { "person_id": adam }], "private_note": "hide it" }),
        )
        .await;
    assert_eq!(g["title"], "Lego");
    assert_eq!(
        (
            g["status"].as_str(),
            g["visibility"].as_str(),
            g["split_mode"].as_str(),
            g["payment_status"].as_str()
        ),
        (Some("idea"), Some("shared"), Some("equal"), Some("unpaid"))
    );
    assert_eq!(g["owner_id"], admin.id().as_str());
    // recipients are ordered by person name
    let names: Vec<&str> = g["recipients"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["person_id"].as_str().unwrap())
        .collect();
    assert_eq!(names, vec![adam.as_str(), zoe.as_str()]);
    assert_eq!(g["private_note"], "hide it");
    assert_eq!(g["shared_with"], json!([]));

    let bad = |body: Value| {
        let app = &app;
        let admin = &admin;
        async move { app.post("/api/gifts", admin, body).await }
    };
    assert_eq!(fields(&bad(json!({})).await)["title"], "required");
    assert_eq!(
        fields(&bad(json!({ "title": "x", "url": "javascript:alert(1)" })).await)["url"],
        "invalid"
    );
    assert_eq!(
        fields(&bad(json!({ "title": "x", "tracking_url": "ftp://x.cz/a" })).await)["tracking_url"],
        "invalid"
    );
    assert_eq!(
        fields(&bad(json!({ "title": "x", "status": "lost" })).await)["status"],
        "invalid"
    );
    assert_eq!(
        fields(&bad(json!({ "title": "x", "actual_price": -1 })).await)["actual_price"],
        "out_of_range"
    );
    assert_eq!(
        fields(&bad(json!({ "title": "x", "actual_price": 100_000_000_001i64 })).await)["actual_price"],
        "out_of_range"
    );
    assert_eq!(
        fields(&bad(json!({ "title": "x", "ordered_at": "2026-13-01" })).await)["ordered_at"],
        "invalid"
    );
    assert_eq!(
        fields(&bad(json!({ "title": "x", "event_id": giftkeeper::util::new_id() })).await)["event_id"],
        "unknown_reference"
    );
    assert_eq!(
        fields(
            &bad(
                json!({ "title": "x", "recipients": [{ "person_id": giftkeeper::util::new_id() }] })
            )
            .await
        )["recipients"],
        "unknown_reference"
    );
    assert_eq!(
        fields(
            &bad(
                json!({ "title": "x", "recipients": [{ "person_id": zoe }, { "person_id": zoe }] })
            )
            .await
        )["recipients"],
        "invalid"
    );
    assert_eq!(
        fields(&bad(json!({ "title": "x", "shared_with": [giftkeeper::util::new_id()] })).await)["shared_with"],
        "unknown_reference"
    );
    assert_eq!(fields(&bad(json!({ "title": "x", "split_mode": "manual", "recipients": [{ "person_id": zoe }] })).await)["recipients"], "required");
    assert_eq!(
        fields(
            &bad(json!({ "title": "x", "visibility": "private", "shared_with": [admin.id()] }))
                .await
        )["shared_with"],
        "invalid"
    );
    assert_eq!(
        fields(&bad(json!({ "title": "x", "refunded_amount": 100 })).await)["refunded_amount"],
        "out_of_range"
    );
    assert_eq!(
        fields(&bad(json!({ "title": "x", "color": "x" })).await)["color"],
        "forbidden_field"
    );
    let many: Vec<Value> = (0..51)
        .map(|_| json!({ "person_id": giftkeeper::util::new_id() }))
        .collect();
    assert_eq!(
        fields(&bad(json!({ "title": "x", "recipients": many })).await)["recipients"],
        "out_of_range"
    );

    // refunds: valid only up to the paid amount
    let paid = app.make_gift(&admin, json!({ "title": "Paid", "actual_price": 10000, "shipping_cost": 500, "payment_status": "paid", "status": "ordered", "refunded_amount": 10500 })).await;
    assert_eq!(paid["refunded_amount"], 10500);
    let id = paid["id"].as_str().unwrap();
    assert_eq!(
        fields(
            &app.patch(
                &format!("/api/gifts/{id}"),
                &admin,
                json!({ "refunded_amount": 10501 })
            )
            .await
        )["refunded_amount"],
        "out_of_range"
    );
    // lowering the price below the refund is rejected as well
    assert_eq!(
        fields(
            &app.patch(
                &format!("/api/gifts/{id}"),
                &admin,
                json!({ "actual_price": 100 })
            )
            .await
        )["refunded_amount"],
        "out_of_range"
    );

    // manual split needs every share
    let m = app.make_gift(&admin, json!({ "title": "Manual", "split_mode": "manual", "estimated_price": 1000, "recipients": [{ "person_id": zoe, "share_amount": 300 }, { "person_id": adam, "share_amount": 700 }] })).await;
    let mid = m["id"].as_str().unwrap();
    let shares: Vec<i64> = m["recipients"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["share_amount"].as_i64().unwrap())
        .collect();
    assert_eq!(shares, vec![700, 300], "ordered by person name");
    assert_eq!(
        fields(
            &app.patch(
                &format!("/api/gifts/{mid}"),
                &admin,
                json!({ "recipients": [{ "person_id": zoe }] })
            )
            .await
        )["recipients"],
        "required"
    );
    let back = app
        .ok(
            "PATCH",
            &format!("/api/gifts/{mid}"),
            &admin,
            Some(json!({ "split_mode": "equal", "recipients": [{ "person_id": zoe }] })),
            200,
        )
        .await;
    assert_eq!(back["recipients"].as_array().unwrap().len(), 1);

    // delete is a soft delete
    app.ok("DELETE", &format!("/api/gifts/{mid}"), &admin, None, 204)
        .await;
    assert_eq!(
        app.get(&format!("/api/gifts/{mid}"), &admin).await.status,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn gift_status_history_and_moving_between_events() {
    let (app, admin) = app_admin().await;
    let a = app
        .make_event(&admin, "Yule", "2026-12-21", json!({}))
        .await;
    let b = app
        .make_event(&admin, "Christmas", "2026-12-24", json!({}))
        .await;
    let eva = app.make_person(&admin, "Eva").await;
    let g = app.make_gift(&admin, json!({ "title": "Scarf", "event_id": a, "estimated_price": 50000, "recipients": [{ "person_id": eva }], "category": "clothes" })).await;
    let id = g["id"].as_str().unwrap();
    let h = app
        .get(&format!("/api/gifts/{id}/history"), &admin)
        .await
        .json();
    assert_eq!(h.as_array().unwrap().len(), 1);
    assert_eq!(
        (
            h[0]["from_status"].is_null(),
            h[0]["to_status"].as_str(),
            h[0]["changed_by_name"].as_str()
        ),
        (true, Some("idea"), Some("Admin"))
    );

    app.ok(
        "PATCH",
        &format!("/api/gifts/{id}"),
        &admin,
        Some(json!({ "status": "selected" })),
        200,
    )
    .await;
    app.ok(
        "PATCH",
        &format!("/api/gifts/{id}"),
        &admin,
        Some(json!({ "status": "selected", "store": "Shop" })),
        200,
    )
    .await; // no status change
    app.ok(
        "PATCH",
        &format!("/api/gifts/{id}"),
        &admin,
        Some(json!({ "status": "ordered", "actual_price": 45000 })),
        200,
    )
    .await;
    let h = app
        .get(&format!("/api/gifts/{id}/history"), &admin)
        .await
        .json();
    let seq: Vec<(Option<&str>, &str)> = h
        .as_array()
        .unwrap()
        .iter()
        .map(|e| (e["from_status"].as_str(), e["to_status"].as_str().unwrap()))
        .collect();
    assert_eq!(
        seq,
        vec![
            (Some("selected"), "ordered"),
            (Some("idea"), "selected"),
            (None, "idea")
        ],
        "newest first"
    );

    // moving to another event keeps every other field
    let moved = app
        .ok(
            "PATCH",
            &format!("/api/gifts/{id}"),
            &admin,
            Some(json!({ "event_id": b })),
            200,
        )
        .await;
    assert_eq!(moved["event_id"], b.as_str());
    assert_eq!(
        (
            moved["title"].as_str(),
            moved["actual_price"].as_i64(),
            moved["status"].as_str(),
            moved["category"].as_str(),
            moved["store"].as_str()
        ),
        (
            Some("Scarf"),
            Some(45000),
            Some("ordered"),
            Some("clothes"),
            Some("Shop")
        )
    );
    assert_eq!(moved["recipients"].as_array().unwrap().len(), 1);
    assert_eq!(
        app.get(&format!("/api/gifts/{id}/history"), &admin)
            .await
            .json()
            .as_array()
            .unwrap()
            .len(),
        3,
        "move adds no history"
    );
    // and out of any event
    let none = app
        .ok(
            "PATCH",
            &format!("/api/gifts/{id}"),
            &admin,
            Some(json!({ "event_id": null })),
            200,
        )
        .await;
    assert!(none["event_id"].is_null());

    // deleting an event detaches its gifts
    app.ok(
        "PATCH",
        &format!("/api/gifts/{id}"),
        &admin,
        Some(json!({ "event_id": a })),
        200,
    )
    .await;
    let v = app.get(&format!("/api/gifts/{id}"), &admin).await.json()["version"]
        .as_i64()
        .unwrap();
    app.ok("DELETE", &format!("/api/events/{a}"), &admin, None, 204)
        .await;
    let after = app.get(&format!("/api/gifts/{id}"), &admin).await.json();
    assert!(after["event_id"].is_null());
    assert_eq!(after["version"].as_i64().unwrap(), v + 1);
}

#[tokio::test]
async fn deleting_a_person_removes_them_from_visible_gift_recipients() {
    let (app, admin) = app_admin().await;
    let eva = app.make_person(&admin, "Eva").await;
    let adam = app.make_person(&admin, "Adam").await;
    let ev = app
        .make_event(&admin, "Yule", "2026-12-21", json!({ "person_id": eva }))
        .await;
    let g = app.make_gift(&admin, json!({ "title": "Shared", "event_id": ev, "recipients": [{ "person_id": eva }, { "person_id": adam }] })).await;
    let id = g["id"].as_str().unwrap();
    app.ok("DELETE", &format!("/api/people/{eva}"), &admin, None, 204)
        .await;
    let g2 = app.get(&format!("/api/gifts/{id}"), &admin).await.json();
    assert_eq!(g2["recipients"].as_array().unwrap().len(), 1);
    assert_eq!(g2["version"], 2);
    assert!(app.get(&format!("/api/events/{ev}"), &admin).await.json()["person_id"].is_null());
}

#[tokio::test]
async fn gift_ownership_rules_for_other_users() {
    let (app, admin) = app_admin().await;
    let anna = app.make_user(&admin, "anna", "member", None).await;
    let g = app
        .make_gift(
            &admin,
            json!({ "title": "Surprise", "private_note": "secret" }),
        )
        .await;
    let id = g["id"].as_str().unwrap();
    // visible (shared, no recipients) → anna can edit ordinary fields …
    let u = app
        .ok(
            "PATCH",
            &format!("/api/gifts/{id}"),
            &anna,
            Some(json!({ "store": "Rohlik", "status": "selected" })),
            200,
        )
        .await;
    assert_eq!(u["store"], "Rohlik");
    assert!(
        u["private_note"].is_null(),
        "private note is never shown to others"
    );
    assert_eq!(u["shared_with"], json!([]));
    // … but not owner-only fields
    for body in [
        json!({ "visibility": "private" }),
        json!({ "private_note": "mine" }),
        json!({ "shared_with": [anna.id()] }),
    ] {
        let r = app.patch(&format!("/api/gifts/{id}"), &anna, body).await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.text());
    }
    // echoing the masked values back is a harmless no-op and never clears the owner's note
    app.ok("PATCH", &format!("/api/gifts/{id}"), &anna, Some(json!({ "private_note": null, "shared_with": [], "visibility": "shared", "store": "Albert" })), 200).await;
    assert_eq!(
        app.get(&format!("/api/gifts/{id}"), &admin).await.json()["private_note"],
        "secret"
    );
    // only the owner may delete (admin role is irrelevant: anna is not admin; make anna's gift deletable by admin? no)
    assert_eq!(
        app.delete(&format!("/api/gifts/{id}"), &anna).await.status,
        StatusCode::FORBIDDEN
    );
    let own = app.make_gift(&anna, json!({ "title": "Anna's" })).await;
    let oid = own["id"].as_str().unwrap();
    assert_eq!(
        app.delete(&format!("/api/gifts/{oid}"), &admin)
            .await
            .status,
        StatusCode::FORBIDDEN,
        "admin role grants no ownership"
    );
    assert_eq!(
        app.delete(&format!("/api/gifts/{oid}"), &anna).await.status,
        StatusCode::NO_CONTENT
    );
    // private visibility drops explicit shares
    let sh = app
        .make_gift(
            &admin,
            json!({ "title": "Sh", "visibility": "selected", "shared_with": [anna.id()] }),
        )
        .await;
    assert_eq!(sh["shared_with"], json!([anna.id()]));
    let shid = sh["id"].as_str().unwrap();
    let p = app
        .ok(
            "PATCH",
            &format!("/api/gifts/{shid}"),
            &admin,
            Some(json!({ "visibility": "private" })),
            200,
        )
        .await;
    assert_eq!(p["shared_with"], json!([]));
    assert_eq!(
        app.get(&format!("/api/gifts/{shid}"), &anna).await.status,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn event_clone_copies_recipients_but_not_gifts() {
    let (app, admin) = app_admin().await;
    let season = app
        .ok(
            "POST",
            "/api/seasons",
            &admin,
            Some(json!({ "name": "S27", "year": 2027 })),
            201,
        )
        .await["id"]
        .as_str()
        .unwrap()
        .to_string();
    let eva = app.make_person(&admin, "Eva").await;
    let adam = app.make_person(&admin, "Adam").await;
    let ev = app.make_event(&admin, "Yule 2026", "2026-12-21", json!({ "kind": "yule", "icon": "sun-snow", "color": "#b08d3c", "budget": 800000, "notes": "n", "recurring": true })).await;
    app.add_recipient(&admin, &ev, &eva, Some(100000)).await;
    app.add_recipient(&admin, &ev, &adam, None).await;
    app.make_gift(&admin, json!({ "title": "Old gift", "event_id": ev }))
        .await;

    let c = app
        .ok(
            "POST",
            &format!("/api/events/{ev}/clone"),
            &admin,
            Some(json!({ "year": 2027, "season_id": season })),
            201,
        )
        .await;
    assert_eq!(
        (
            c["name"].as_str(),
            c["date"].as_str(),
            c["year"].as_i64(),
            c["status"].as_str()
        ),
        (
            Some("Yule 2027"),
            Some("2027-12-22"),
            Some(2027),
            Some("active")
        ),
        "default date is the 2027 solstice, year in name replaced"
    );
    assert_eq!(
        (
            c["kind"].as_str(),
            c["icon"].as_str(),
            c["color"].as_str(),
            c["budget"].as_i64(),
            c["notes"].as_str(),
            c["recurring"].as_bool()
        ),
        (
            Some("yule"),
            Some("sun-snow"),
            Some("#b08d3c"),
            Some(800000),
            Some("n"),
            Some(true)
        )
    );
    assert_eq!(
        (c["source_event_id"].as_str(), c["season_id"].as_str()),
        (Some(ev.as_str()), Some(season.as_str()))
    );
    let cid = c["id"].as_str().unwrap();
    let recs = app.get("/api/event-recipients", &admin).await.json();
    let mine: Vec<&Value> = recs
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["event_id"] == cid)
        .collect();
    assert_eq!(mine.len(), 2);
    let budgets: Vec<Option<i64>> = {
        let mut v: Vec<(String, Option<i64>)> = mine
            .iter()
            .map(|r| {
                (
                    r["person_id"].as_str().unwrap().to_string(),
                    r["budget"].as_i64(),
                )
            })
            .collect();
        v.sort();
        v.into_iter().map(|x| x.1).collect()
    };
    assert!(budgets.contains(&Some(100000)) && budgets.contains(&None));
    let gifts = app
        .get(&format!("/api/gifts?event_id={cid}"), &admin)
        .await
        .json();
    assert!(gifts.as_array().unwrap().is_empty(), "gifts are not cloned");
    assert_eq!(
        app.get("/api/gifts", &admin)
            .await
            .json()
            .as_array()
            .unwrap()
            .len(),
        1
    );
    // explicit date / name; validation
    let c2 = app
        .ok(
            "POST",
            &format!("/api/events/{ev}/clone"),
            &admin,
            Some(json!({ "year": 2028, "date": "2028-12-20", "name": "Custom" })),
            201,
        )
        .await;
    assert_eq!(
        (c2["date"].as_str(), c2["name"].as_str()),
        (Some("2028-12-20"), Some("Custom"))
    );
    assert_eq!(
        fields(
            &app.post(&format!("/api/events/{ev}/clone"), &admin, json!({}))
                .await
        )["year"],
        "required"
    );
    assert_eq!(
        app.post(
            &format!("/api/events/{}/clone", giftkeeper::util::new_id()),
            &admin,
            json!({ "year": 2027 })
        )
        .await
        .status,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn event_templates_localized() {
    let (app, admin) = app_admin().await;
    let t = app
        .get("/api/event-templates?year=2027", &admin)
        .await
        .json();
    let kinds: Vec<&str> = t
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["kind"].as_str().unwrap())
        .collect();
    assert_eq!(
        kinds,
        vec![
            "yule",
            "christmas",
            "birthday",
            "nameday",
            "anniversary",
            "custom"
        ]
    );
    assert_eq!(
        (
            t[0]["date"].as_str(),
            t[1]["date"].as_str(),
            t[1]["name"].as_str()
        ),
        (Some("2027-12-22"), Some("2027-12-24"), Some("Vánoce"))
    );
    assert!(t[2]["date"].is_null());
    app.ok(
        "PATCH",
        "/api/me",
        &admin,
        Some(json!({ "locale": "en" })),
        200,
    )
    .await;
    let admin = app.login_ok("admin").await;
    let t = app
        .get("/api/event-templates?year=2028", &admin)
        .await
        .json();
    assert_eq!(
        (
            t[0]["date"].as_str(),
            t[1]["name"].as_str(),
            t[2]["name"].as_str()
        ),
        (Some("2028-12-21"), Some("Christmas"), Some("Birthday"))
    );
    assert_eq!(
        app.get("/api/event-templates?year=1700", &admin)
            .await
            .status,
        StatusCode::UNPROCESSABLE_ENTITY
    );
}

#[tokio::test]
async fn gift_search_filter_sort() {
    let (app, admin) = app_admin().await;
    let ev26 = app
        .make_event(&admin, "Yule 26", "2026-12-21", json!({}))
        .await;
    let ev25 = app
        .make_event(&admin, "Yule 25", "2025-12-21", json!({}))
        .await;
    let eva = app.make_person(&admin, "Eva Nováková").await;
    let adam = app.make_person(&admin, "Adam").await;
    app.ok(
        "PATCH",
        &format!("/api/people/{adam}"),
        &admin,
        Some(json!({ "nickname": "Áďa", "group_id": "00000000-0000-4000-8000-000000000002" })),
        200,
    )
    .await;
    let a = app.make_gift(&admin, json!({ "title": "Kniha o šípkové Růžence", "event_id": ev26, "estimated_price": 30000, "status": "selected", "recipients": [{ "person_id": eva }], "priority": "high", "store": "Luxor", "category": "books" })).await;
    let b = app.make_gift(&admin, json!({ "title": "Čokoláda", "event_id": ev26, "actual_price": 9000, "shipping_cost": 1000, "status": "ordered", "payment_status": "paid", "recipients": [{ "person_id": adam }], "expected_delivery_at": "2026-12-10", "private_note": "tajné-slovo" })).await;
    let c = app.make_gift(&admin, json!({ "title": "Nápad bez události", "status": "idea", "priority": "low", "recipients": [{ "person_id": adam }, { "person_id": eva }] })).await;
    let d = app.make_gift(&admin, json!({ "title": "Starý dárek", "event_id": ev25, "estimated_price": 500, "status": "given", "payment_status": "paid" })).await;
    let ids = |q: &str| {
        let app = &app;
        let admin = &admin;
        let q = q.to_string();
        async move { ids(&app.get(&format!("/api/gifts{q}"), admin).await.json()) }
    };
    let (ia, ib, ic, id_) = (
        a["id"].as_str().unwrap().to_string(),
        b["id"].as_str().unwrap().to_string(),
        c["id"].as_str().unwrap().to_string(),
        d["id"].as_str().unwrap().to_string(),
    );
    let sorted = |mut v: Vec<String>| {
        v.sort();
        v
    };
    assert_eq!(sorted(ids("").await).len(), 4);
    assert_eq!(
        ids("?q=RŮŽENCE").await,
        vec![ia.clone()],
        "case-insensitive for non-ASCII"
    );
    assert_eq!(ids("?q=luxor").await, vec![ia.clone()]);
    assert_eq!(ids("?q=books").await, vec![ia.clone()]);
    assert_eq!(
        ids("?q=tajné").await,
        vec![ib.clone()],
        "owner sees the private note in search"
    );
    assert_eq!(
        sorted(ids("?q=nováková").await),
        sorted(vec![ia.clone(), ic.clone()]),
        "recipient names"
    );
    assert_eq!(
        sorted(ids("?q=áďa").await),
        sorted(vec![ib.clone(), ic.clone()]),
        "recipient nicknames"
    );
    assert_eq!(
        sorted(ids("?year=2026").await),
        sorted(vec![ia.clone(), ib.clone()])
    );
    assert_eq!(ids("?year=2025").await, vec![id_.clone()]);
    assert_eq!(ids("?event_id=none").await, vec![ic.clone()]);
    assert_eq!(
        sorted(ids(&format!("?event_id={ev26}")).await),
        sorted(vec![ia.clone(), ib.clone()])
    );
    assert_eq!(
        sorted(ids(&format!("?person_id={adam}")).await),
        sorted(vec![ib.clone(), ic.clone()])
    );
    assert_eq!(
        sorted(ids("?group_id=00000000-0000-4000-8000-000000000002").await),
        sorted(vec![ib.clone(), ic.clone()])
    );
    assert_eq!(
        sorted(ids("?status=ordered,selected").await),
        sorted(vec![ia.clone(), ib.clone()])
    );
    assert_eq!(ids("?priority=high").await, vec![ia.clone()]);
    assert_eq!(
        sorted(ids("?min_price=10000").await),
        sorted(vec![ia.clone(), ib.clone()])
    );
    assert_eq!(
        sorted(ids("?max_price=500").await),
        sorted(vec![id_.clone(), ic.clone()])
    );
    assert_eq!(
        ids("?unpaid=true").await.len(),
        2,
        "idea and selected are unpaid"
    );
    assert_eq!(
        sorted(ids("?unwrapped=true").await),
        sorted(vec![ia.clone(), ib.clone()])
    );
    assert_eq!(ids("?undelivered=true").await, vec![ib.clone()]);
    assert_eq!(ids("?ideas=true").await, vec![ic.clone()]);
    assert_eq!(
        ids("?year=2026&status=selected&q=kniha").await,
        vec![ia.clone()],
        "filters are AND-combined"
    );
    // sorting
    assert_eq!(
        ids("?sort=title&order=asc").await,
        vec![ib.clone(), ia.clone(), ic.clone(), id_.clone()],
        "Czech collation: Č < K < N < S"
    );
    assert_eq!(ids("?sort=price&order=desc").await.first().unwrap(), &ia);
    assert_eq!(ids("?sort=price&order=asc").await.first().unwrap(), &ic);
    assert_eq!(ids("?sort=priority&order=desc").await.first().unwrap(), &ia);
    assert_eq!(ids("?sort=status&order=asc").await.first().unwrap(), &ic);
    assert_eq!(
        ids("?sort=event_date&order=asc").await.first().unwrap(),
        &id_
    );
    assert_eq!(
        ids("?sort=event_date&order=desc").await.last().unwrap(),
        &ic,
        "gifts without event always last"
    );
    assert_eq!(
        ids("?sort=expected_delivery_at").await.first().unwrap(),
        &ib
    );
    assert_eq!(
        app.get("/api/gifts?sort=owner_id", &admin).await.status,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        app.get("/api/gifts?sort=title;DROP", &admin).await.status,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        app.get("/api/gifts?order=sideways", &admin).await.status,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        app.get("/api/gifts?year=abc", &admin).await.status,
        StatusCode::BAD_REQUEST
    );
}

#[tokio::test]
async fn concurrent_writes_are_serialised_without_server_errors() {
    let (app, admin) = app_admin().await;
    let g = app
        .make_gift(&admin, json!({ "title": "Race", "store": "start" }))
        .await;
    let id = g["id"].as_str().unwrap().to_string();

    // eight writers editing the same version: exactly one wins, the others get 409 (never 500/busy)
    let mut handles = Vec::new();
    for i in 0..8 {
        let router = app.router.clone();
        let (cookie, csrf, id) = (admin.cookie.clone(), admin.csrf.clone(), id.clone());
        handles.push(tokio::spawn(async move {
            use tower::ServiceExt;
            let req = axum::http::Request::builder()
                .method("PATCH")
                .uri(format!("/api/gifts/{id}"))
                .header("host", "localhost")
                .header("cookie", cookie)
                .header("x-csrf-token", csrf)
                .header("content-type", "application/json")
                .body(axum::body::Body::from(
                    json!({ "version": 1, "store": format!("writer {i}") }).to_string(),
                ))
                .unwrap();
            router.oneshot(req).await.unwrap().status().as_u16()
        }));
    }
    let mut statuses = Vec::new();
    for h in handles {
        statuses.push(h.await.unwrap());
    }
    assert_eq!(
        statuses.iter().filter(|s| **s == 200).count(),
        1,
        "{statuses:?}"
    );
    assert_eq!(
        statuses.iter().filter(|s| **s == 409).count(),
        7,
        "{statuses:?}"
    );

    // many parallel creates all succeed and get unique, gap-free-enough sequence numbers
    let mut handles = Vec::new();
    for i in 0..20 {
        let router = app.router.clone();
        let (cookie, csrf) = (admin.cookie.clone(), admin.csrf.clone());
        handles.push(tokio::spawn(async move {
            use tower::ServiceExt;
            let req = axum::http::Request::builder()
                .method("POST")
                .uri("/api/people")
                .header("host", "localhost")
                .header("cookie", cookie)
                .header("x-csrf-token", csrf)
                .header("content-type", "application/json")
                .body(axum::body::Body::from(
                    json!({ "name": format!("P{i}") }).to_string(),
                ))
                .unwrap();
            router.oneshot(req).await.unwrap().status().as_u16()
        }));
    }
    for h in handles {
        assert_eq!(h.await.unwrap(), 201);
    }
    let mut seqs: Vec<i64> = sqlx::query_scalar("SELECT seq FROM people WHERE deleted_at IS NULL")
        .fetch_all(&app.state.pool)
        .await
        .unwrap();
    seqs.sort_unstable();
    seqs.dedup();
    assert_eq!(seqs.len(), 20, "every change got its own seq");
}
