//! The privacy contract: a user linked to a recipient never sees the gift (role is irrelevant)
//! unless the owner explicitly shares it, and no endpoint leaks it indirectly.

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::{Value, json};

struct World {
    app: TestApp,
    root: Session,
    olga: Session,
    eva_u: Session,
    boss: Session,
    otto: Session,
    eva: String,
    boss_p: String,
    zoe: String,
    mia: String,
    season: String,
    ev_up: String,
    year: i64,
}

async fn world() -> World {
    let app = TestApp::new().await;
    let root = app.setup_admin().await;
    let t = today();
    let year = i64::from(t.year());
    let date = t
        .checked_add(jiff::Span::new().days(5))
        .unwrap()
        .to_string();
    let (eva, boss_p, zoe, mia) = (
        app.make_person(&root, "Eva").await,
        app.make_person(&root, "Boss").await,
        app.make_person(&root, "Zoe").await,
        app.make_person(&root, "Mia").await,
    );
    let olga = app.make_user(&root, "olga", "member", None).await;
    let eva_u = app.make_user(&root, "eva_u", "member", Some(&eva)).await;
    let boss = app.make_user(&root, "boss", "admin", Some(&boss_p)).await;
    let otto = app.make_user(&root, "otto", "member", None).await;
    let season = app
        .ok(
            "POST",
            "/api/seasons",
            &root,
            Some(json!({ "name": "S", "year": year, "budget": 50000 })),
            201,
        )
        .await["id"]
        .as_str()
        .unwrap()
        .to_string();
    let ev_up = app
        .make_event(
            &root,
            "Upcoming",
            &date,
            json!({ "year": year, "season_id": season, "budget": 30000 }),
        )
        .await;
    app.add_recipient(&root, &ev_up, &eva, Some(11111)).await;
    app.add_recipient(&root, &ev_up, &boss_p, Some(22222)).await;
    app.add_recipient(&root, &ev_up, &zoe, None).await;
    app.add_recipient(&root, &ev_up, &mia, None).await;
    app.ok(
        "PATCH",
        &format!("/api/people/{eva}"),
        &root,
        Some(json!({ "default_budget": 77777 })),
        200,
    )
    .await;
    app.ok(
        "PUT",
        &format!("/api/year-budgets/{year}"),
        &root,
        Some(json!({ "budget": 90000 })),
        200,
    )
    .await;
    // visible baseline gifts (not for eva or boss)
    app.make_gift(&olga, json!({ "title": "V1 for Zoe", "event_id": ev_up, "estimated_price": 1000, "category": "toys", "recipients": [{ "person_id": zoe }] })).await;
    app.make_gift(&olga, json!({ "title": "V2 for Mia", "event_id": ev_up, "actual_price": 2000, "status": "ordered", "expected_delivery_at": "2020-01-01", "recipients": [{ "person_id": mia }] })).await;
    World {
        app,
        root,
        olga,
        eva_u,
        boss,
        otto,
        eva,
        boss_p,
        zoe,
        mia,
        season,
        ev_up,
        year,
    }
}

/// Everything a viewer can read about gifts, in a normalised form (volatile fields removed).
async fn snapshot(w: &World, s: &Session) -> Value {
    let a = &w.app;
    let mut summaries = Vec::new();
    for p in [&w.eva, &w.boss_p, &w.zoe, &w.mia] {
        summaries.push(a.get(&format!("/api/people/{p}/summary"), s).await.json());
    }
    let mut export = a.get("/api/export/data.json", s).await.json();
    export.as_object_mut().unwrap().remove("exported_at");
    let mut pull = a.get("/api/sync/pull", s).await.json();
    pull.as_object_mut().unwrap().remove("cursor");
    let year = w.year;
    json!({
        "dashboard": a.get("/api/dashboard", s).await.json(),
        "overview": a.get(&format!("/api/seasons/{}/overview", w.season), s).await.json(),
        "summaries": summaries,
        "stats": a.get(&format!("/api/stats?year={year}"), s).await.json(),
        "budgets": a.get(&format!("/api/budgets?year={year}"), s).await.json(),
        "gifts": a.get("/api/gifts", s).await.json(),
        "gifts_year": a.get(&format!("/api/gifts?year={year}&sort=price"), s).await.json(),
        "gifts_event": a.get(&format!("/api/gifts?event_id={}", w.ev_up), s).await.json(),
        "gifts_ideas": a.get("/api/gifts?ideas=true", s).await.json(),
        "gifts_unpaid": a.get("/api/gifts?unpaid=true&min_price=1", s).await.json(),
        "gifts_person": a.get(&format!("/api/gifts?person_id={}", w.eva), s).await.json(),
        "search_title": a.get("/api/gifts?q=HIDDEN", s).await.json(),
        "search_note": a.get("/api/gifts?q=confidential", s).await.json(),
        "search_store": a.get("/api/gifts?q=SecretShop", s).await.json(),
        "csv": a.get("/api/export/gifts.csv", s).await.text(),
        "csv_search": a.get("/api/export/gifts.csv?q=HIDDEN", s).await.text(),
        "export": export,
        "pull": pull,
    })
}

async fn hidden_both(w: &World, photo: Option<&str>) -> Value {
    w.app
        .make_gift(
            &w.olga,
            json!({ "title": "HIDDEN-both", "description": "confidential details", "event_id": w.ev_up, "actual_price": 99999, "shipping_cost": 500, "status": "selected",
                    "store": "SecretShop", "category": "jewelry", "private_note": "confidential note", "photo_id": photo,
                    "recipients": [{ "person_id": w.eva }, { "person_id": w.boss_p }, { "person_id": w.zoe }] }),
        )
        .await
}

#[tokio::test]
async fn recipient_linked_users_never_see_hidden_gifts_anywhere() {
    let w = world().await;
    let base_eva = snapshot(&w, &w.eva_u).await;
    let base_boss = snapshot(&w, &w.boss).await;
    // sanity: the snapshot is meaningful (baseline gifts visible, aggregates non-trivial)
    assert_eq!(base_eva["gifts"].as_array().unwrap().len(), 2);
    assert!(
        base_eva["dashboard"]["upcoming_events"][0]["money"]["expected"]
            .as_i64()
            .unwrap()
            > 0
    );
    assert!(base_eva["csv"].as_str().unwrap().contains("V1 for Zoe"));

    // a photo that belongs to the hidden gift only
    let up = w
        .app
        .upload("/api/photos", &w.olga, "secret.png", &png(64, 48))
        .await;
    assert_eq!(up.status, StatusCode::CREATED, "{}", up.text());
    let photo = up.json()["id"].as_str().unwrap().to_string();
    let hidden = hidden_both(&w, Some(&photo)).await;
    let hid = hidden["id"].as_str().unwrap().to_string();

    // owner and unlinked users see it
    assert_eq!(
        w.app
            .get(&format!("/api/gifts/{hid}"), &w.olga)
            .await
            .status,
        StatusCode::OK
    );
    assert_eq!(
        w.app
            .get(&format!("/api/gifts/{hid}"), &w.otto)
            .await
            .status,
        StatusCode::OK
    );
    assert_eq!(
        w.app
            .get(&format!("/api/gifts/{hid}"), &w.root)
            .await
            .status,
        StatusCode::OK,
        "unlinked admin sees shared gifts"
    );
    assert_eq!(
        w.app
            .get(&format!("/api/photos/{photo}"), &w.otto)
            .await
            .status,
        StatusCode::OK
    );

    // no aggregate, list, search, export or sync output changes for the recipients
    assert_eq!(snapshot(&w, &w.eva_u).await, base_eva, "eva_u leaks");
    assert_eq!(
        snapshot(&w, &w.boss).await,
        base_boss,
        "boss (admin role) leaks"
    );

    for (name, s) in [("eva_u", &w.eva_u), ("boss", &w.boss)] {
        let g = format!("/api/gifts/{hid}");
        assert_eq!(
            w.app.get(&g, s).await.status,
            StatusCode::NOT_FOUND,
            "{name} get"
        );
        assert_eq!(
            w.app.get(&format!("{g}/history"), s).await.status,
            StatusCode::NOT_FOUND,
            "{name} history"
        );
        assert_eq!(
            w.app.patch(&g, s, json!({ "store": "x" })).await.status,
            StatusCode::NOT_FOUND,
            "{name} patch"
        );
        assert_eq!(
            w.app.delete(&g, s).await.status,
            StatusCode::NOT_FOUND,
            "{name} delete"
        );
        assert_eq!(
            w.app.get(&format!("/api/photos/{photo}"), s).await.status,
            StatusCode::NOT_FOUND,
            "{name} photo"
        );
        assert_eq!(
            w.app
                .get(&format!("/api/photos/{photo}?size=thumb"), s)
                .await
                .status,
            StatusCode::NOT_FOUND,
            "{name} thumb"
        );
        // sync push cannot touch or probe it
        let op = |action: &str| json!({ "ops": [{ "op_id": giftkeeper::util::new_id(), "entity": "gift", "id": hid, "action": action, "base_version": 1, "base": { "store": "SecretShop" }, "changes": { "store": "x" } }] });
        for action in ["update", "delete"] {
            let r = w.app.post("/api/sync/push", s, op(action)).await.json();
            assert_eq!(
                r["results"][0]["status"], "rejected",
                "{name} {action}: {r}"
            );
            assert_eq!(r["results"][0]["error"]["error"], "not_found");
            assert!(r["results"][0].get("record").is_none());
        }
        // moving a visible gift cannot be abused either: adding oneself as recipient is refused
    }
    // untouched by the attempts above
    assert_eq!(
        w.app
            .get(&format!("/api/gifts/{hid}"), &w.olga)
            .await
            .json()["store"],
        "SecretShop"
    );
    assert_eq!(snapshot(&w, &w.eva_u).await, base_eva);

    // a second gift only for eva (boss can see this one): eva's view stays at baseline
    let for_eva = w.app.make_gift(&w.olga, json!({ "title": "HIDDEN-eva-only", "event_id": w.ev_up, "estimated_price": 555, "recipients": [{ "person_id": w.eva }] })).await;
    assert_eq!(snapshot(&w, &w.eva_u).await, base_eva);
    assert_eq!(
        w.app
            .get(
                &format!("/api/gifts/{}", for_eva["id"].as_str().unwrap()),
                &w.boss
            )
            .await
            .status,
        StatusCode::OK
    );
    assert_ne!(snapshot(&w, &w.boss).await["gifts"], base_boss["gifts"]);

    // delta sync: after the baseline cursor nothing about the hidden gifts arrives
    let pull0 = w.app.get("/api/sync/pull", &w.eva_u).await.json();
    let cursor = pull0["cursor"].as_str().unwrap().to_string();
    w.app
        .ok(
            "PATCH",
            &format!("/api/gifts/{hid}"),
            &w.olga,
            Some(json!({ "title": "HIDDEN-both v2" })),
            200,
        )
        .await;
    let delta = w
        .app
        .get(&format!("/api/sync/pull?since={cursor}"), &w.eva_u)
        .await
        .json();
    assert!(delta["changes"]["gift"].as_array().unwrap().is_empty());
    assert_eq!(delta["gift_ids"], pull0["gift_ids"]);
    assert!(!delta.to_string().contains("HIDDEN"));
    assert!(!snapshot(&w, &w.eva_u).await.to_string().contains("HIDDEN"));
    assert!(
        !snapshot(&w, &w.boss)
            .await
            .to_string()
            .replace("HIDDEN-eva-only", "")
            .contains("HIDDEN")
    );
    assert!(
        !snapshot(&w, &w.eva_u)
            .await
            .to_string()
            .contains("SecretShop")
    );
    assert!(
        !snapshot(&w, &w.eva_u)
            .await
            .to_string()
            .contains("confidential")
    );

    // explicit share reveals the gift to eva only; boss stays blind
    w.app
        .ok(
            "PATCH",
            &format!("/api/gifts/{hid}"),
            &w.olga,
            Some(json!({ "shared_with": [w.eva_u.id()] })),
            200,
        )
        .await;
    assert_eq!(
        w.app
            .get(&format!("/api/gifts/{hid}"), &w.eva_u)
            .await
            .status,
        StatusCode::OK
    );
    let seen = w
        .app
        .get(&format!("/api/gifts/{hid}"), &w.eva_u)
        .await
        .json();
    assert!(
        seen["private_note"].is_null(),
        "shared users never see the private note"
    );
    assert_eq!(
        seen["shared_with"],
        json!([]),
        "shared_with is for the owner only"
    );
    assert_eq!(
        w.app
            .get(&format!("/api/gifts/{hid}/history"), &w.eva_u)
            .await
            .status,
        StatusCode::OK
    );
    assert_eq!(
        w.app
            .get(&format!("/api/photos/{photo}"), &w.eva_u)
            .await
            .status,
        StatusCode::OK
    );
    assert!(ids(&w.app.get("/api/gifts?q=HIDDEN", &w.eva_u).await.json()).contains(&hid));
    assert!(
        w.app
            .get("/api/export/gifts.csv", &w.eva_u)
            .await
            .text()
            .contains("HIDDEN-both v2")
    );
    assert!(
        w.app.get("/api/sync/pull", &w.eva_u).await.json()["gift_ids"]
            .as_array()
            .unwrap()
            .iter()
            .any(|g| g == hid.as_str())
    );
    let dash = w.app.get("/api/dashboard", &w.eva_u).await.json();
    assert!(
        dash["to_buy"]
            .as_array()
            .unwrap()
            .iter()
            .any(|g| g["id"] == hid.as_str()),
        "now part of the dashboard"
    );
    assert_eq!(
        snapshot(&w, &w.boss).await["gifts"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|g| g["id"] == hid.as_str())
            .count(),
        0
    );
    assert_eq!(
        w.app
            .get(&format!("/api/gifts/{hid}"), &w.boss)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    // the incremental pull delivers the newly visible gift (share bumped its seq)
    let delta = w
        .app
        .get(&format!("/api/sync/pull?since={cursor}"), &w.eva_u)
        .await
        .json();
    assert!(ids(&delta["changes"]["gift"]).contains(&hid));
    // unsharing hides it again, and the manifest drops it
    w.app
        .ok(
            "PATCH",
            &format!("/api/gifts/{hid}"),
            &w.olga,
            Some(json!({ "shared_with": [] })),
            200,
        )
        .await;
    assert_eq!(
        w.app
            .get(&format!("/api/gifts/{hid}"), &w.eva_u)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    assert!(
        !w.app.get("/api/sync/pull", &w.eva_u).await.json()["gift_ids"]
            .as_array()
            .unwrap()
            .iter()
            .any(|g| g == hid.as_str())
    );
}

#[tokio::test]
async fn visibility_modes_private_selected_shared() {
    let w = world().await;
    let g = |vis: &str, shared: Vec<String>| {
        let w = &w;
        let vis = vis.to_string();
        async move {
            w.app
                .make_gift(&w.olga, json!({ "title": format!("mode-{vis}"), "visibility": vis, "shared_with": shared, "recipients": [{ "person_id": w.zoe }] }))
                .await["id"]
                .as_str()
                .unwrap()
                .to_string()
        }
    };
    let private = g("private", vec![]).await;
    let selected = g("selected", vec![w.otto.id()]).await;
    let shared = g("shared", vec![]).await;
    let status = |s: &Session, id: &str| {
        let w = &w;
        let (s, id) = (s.clone(), id.to_string());
        async move {
            w.app
                .get(&format!("/api/gifts/{id}"), &s)
                .await
                .status
                .as_u16()
        }
    };
    for (viewer, expect) in [
        ("olga", [200, 200, 200]),
        ("otto", [404, 200, 200]),
        ("root", [404, 404, 200]),
        ("eva_u", [404, 404, 200]),
        ("boss", [404, 404, 200]),
    ] {
        let s = match viewer {
            "olga" => &w.olga,
            "otto" => &w.otto,
            "root" => &w.root,
            "eva_u" => &w.eva_u,
            _ => &w.boss,
        };
        assert_eq!(
            [
                status(s, &private).await,
                status(s, &selected).await,
                status(s, &shared).await
            ],
            expect,
            "{viewer}"
        );
    }
    // recipient Zoe linked to a user: shared gift becomes hidden for that user
    let zoe_u = w
        .app
        .make_user(&w.root, "zoe_u", "member", Some(&w.zoe))
        .await;
    assert_eq!(
        [
            status(&zoe_u, &private).await,
            status(&zoe_u, &selected).await,
            status(&zoe_u, &shared).await
        ],
        [404, 404, 404]
    );
    // linking a user to a recipient later hides gifts that were visible before, and re-syncs gifts
    let pull = w.app.get("/api/sync/pull", &w.otto).await.json();
    assert!(
        pull["gift_ids"]
            .as_array()
            .unwrap()
            .iter()
            .any(|x| x == shared.as_str())
    );
    let cursor = pull["cursor"].as_str().unwrap().to_string();
    let otto_id = w.otto.id();
    w.app
        .ok(
            "PATCH",
            &format!("/api/users/{otto_id}"),
            &w.root,
            Some(json!({ "person_id": w.zoe })),
            409,
        )
        .await; // zoe already linked to zoe_u
    let zid = zoe_u.id();
    w.app
        .ok(
            "PATCH",
            &format!("/api/users/{zid}"),
            &w.root,
            Some(json!({ "person_id": null })),
            200,
        )
        .await;
    assert_eq!(
        status(&zoe_u, &shared).await,
        200,
        "unlinked → visible again"
    );
    let delta = w
        .app
        .get(&format!("/api/sync/pull?since={cursor}"), &zoe_u)
        .await
        .json();
    assert!(
        ids(&delta["changes"]["gift"]).contains(&shared),
        "gifts are re-synced after a link change"
    );
    w.app
        .ok(
            "PATCH",
            &format!("/api/users/{otto_id}"),
            &w.root,
            Some(json!({ "person_id": w.zoe })),
            200,
        )
        .await;
    assert_eq!(status(&w.otto, &shared).await, 404);
}

#[tokio::test]
async fn users_cannot_make_a_gift_invisible_to_themselves_by_adding_their_own_person() {
    let w = world().await;
    let g = w
        .app
        .make_gift(
            &w.olga,
            json!({ "title": "Edit me", "recipients": [{ "person_id": w.zoe }] }),
        )
        .await;
    let id = g["id"].as_str().unwrap();
    let r = w
        .app
        .patch(
            &format!("/api/gifts/{id}"),
            &w.otto,
            json!({ "recipients": [{ "person_id": w.zoe }, { "person_id": w.mia }] }),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
    // eva_u (linked to eva) cannot even see a gift for eva, hence cannot edit it
    let for_eva = w
        .app
        .make_gift(
            &w.olga,
            json!({ "title": "For Eva", "recipients": [{ "person_id": w.eva }] }),
        )
        .await;
    assert_eq!(
        w.app
            .patch(
                &format!("/api/gifts/{}", for_eva["id"].as_str().unwrap()),
                &w.eva_u,
                json!({ "store": "x" })
            )
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    // a visible-to-eva gift (no recipient link) cannot be turned into a self-hiding one
    let g2 = w
        .app
        .make_gift(&w.olga, json!({ "title": "Edit me 2" }))
        .await;
    let id2 = g2["id"].as_str().unwrap();
    let r = w
        .app
        .patch(
            &format!("/api/gifts/{id2}"),
            &w.eva_u,
            json!({ "recipients": [{ "person_id": w.eva }] }),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.text());
    assert_eq!(
        w.app
            .get(&format!("/api/gifts/{id2}"), &w.olga)
            .await
            .json()["recipients"],
        json!([]),
        "rolled back"
    );
}

#[tokio::test]
async fn deleting_a_recipient_person_does_not_reveal_the_gift() {
    let w = world().await;
    let hidden = hidden_both(&w, None).await;
    let hid = hidden["id"].as_str().unwrap();
    // zoe (visible recipient) is the only unlinked one; delete the *linked* person's record
    w.app
        .ok(
            "DELETE",
            &format!("/api/people/{}", w.eva),
            &w.root,
            None,
            204,
        )
        .await;
    assert_eq!(
        w.app
            .get(&format!("/api/gifts/{hid}"), &w.eva_u)
            .await
            .status,
        StatusCode::NOT_FOUND,
        "still hidden from the user linked to the deleted person"
    );
    assert_eq!(
        w.app
            .get(&format!("/api/gifts/{hid}"), &w.boss)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    // the visible recipient list no longer contains the deleted person
    let rec = w
        .app
        .get(&format!("/api/gifts/{hid}"), &w.olga)
        .await
        .json();
    assert_eq!(rec["recipients"].as_array().unwrap().len(), 2);
    // editing recipients keeps the hidden link row
    w.app
        .ok(
            "PATCH",
            &format!("/api/gifts/{hid}"),
            &w.olga,
            Some(json!({ "recipients": [{ "person_id": w.zoe }] })),
            200,
        )
        .await;
    assert_eq!(
        w.app
            .get(&format!("/api/gifts/{hid}"), &w.eva_u)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn masked_budgets_for_the_linked_person() {
    let w = world().await;
    // eva_u: own person and own recipient row are masked, everything else is visible
    let people = w.app.get("/api/people", &w.eva_u).await.json();
    let budget = |pid: &str, list: &Value| {
        list.as_array()
            .unwrap()
            .iter()
            .find(|p| p["id"] == pid)
            .unwrap()["default_budget"]
            .clone()
    };
    assert!(budget(&w.eva, &people).is_null());
    assert!(
        w.app
            .get(&format!("/api/people/{}", w.eva), &w.eva_u)
            .await
            .json()["default_budget"]
            .is_null()
    );
    assert_eq!(
        budget(&w.eva, &w.app.get("/api/people", &w.otto).await.json()),
        77777,
        "others see the real value"
    );
    let recs = w.app.get("/api/event-recipients", &w.eva_u).await.json();
    let rb = |pid: &str, list: &Value| {
        list.as_array()
            .unwrap()
            .iter()
            .find(|r| r["person_id"] == pid)
            .unwrap()["budget"]
            .clone()
    };
    assert!(rb(&w.eva, &recs).is_null());
    assert_eq!(
        rb(&w.boss_p, &recs),
        22222,
        "other people's budgets stay visible"
    );
    assert_eq!(
        rb(
            &w.eva,
            &w.app.get("/api/event-recipients", &w.otto).await.json()
        ),
        11111
    );
    // sync, export and read models are masked too
    let pull = w.app.get("/api/sync/pull", &w.eva_u).await.json();
    assert!(
        pull["changes"]["person"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["id"] == w.eva.as_str())
            .unwrap()["default_budget"]
            .is_null()
    );
    assert!(
        pull["changes"]["event_recipient"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["person_id"] == w.eva.as_str())
            .unwrap()["budget"]
            .is_null()
    );
    let export = w.app.get("/api/export/data.json", &w.eva_u).await.text();
    assert!(!export.contains("77777") && !export.contains("11111"));
    assert!(
        w.app
            .get("/api/export/data.json", &w.otto)
            .await
            .text()
            .contains("77777")
    );
    let budgets = w
        .app
        .get(&format!("/api/budgets?year={}", w.year), &w.eva_u)
        .await
        .json();
    let line = budgets["events"][0]["people"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["person_id"] == w.eva.as_str())
        .unwrap()
        .clone();
    assert!(
        line["budget"].is_null(),
        "no fallback to the masked default either"
    );
    let overview = w
        .app
        .get(&format!("/api/seasons/{}/overview", w.season), &w.eva_u)
        .await
        .json();
    let row = overview["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["person_id"] == w.eva.as_str())
        .unwrap()
        .clone();
    assert_eq!(
        (
            row["is_self"].as_bool(),
            row["cells"][&w.ev_up]["state"].as_str()
        ),
        (Some(true), Some("self"))
    );
    assert!(row["cells"][&w.ev_up]["budget"].is_null());
    let summary = w
        .app
        .get(&format!("/api/people/{}/summary", w.eva), &w.eva_u)
        .await
        .json();
    assert!(summary["person"]["default_budget"].is_null());

    // the viewer cannot set masked values for their own person, nor "clear" them
    let id = &w.eva;
    let r = w
        .app
        .patch(
            &format!("/api/people/{id}"),
            &w.eva_u,
            json!({ "default_budget": 1 }),
        )
        .await;
    assert_eq!(
        (
            r.status,
            r.json()["fields"]["default_budget"]
                .as_str()
                .unwrap()
                .to_string()
        ),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            "forbidden_field".to_string()
        )
    );
    w.app
        .ok(
            "PATCH",
            &format!("/api/people/{id}"),
            &w.eva_u,
            Some(json!({ "default_budget": null, "nickname": "Evi" })),
            200,
        )
        .await;
    assert_eq!(
        budget(id, &w.app.get("/api/people", &w.otto).await.json()),
        77777,
        "masked null is not a clear"
    );
    let recid = recs
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["person_id"] == w.eva.as_str())
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let r = w
        .app
        .patch(
            &format!("/api/event-recipients/{recid}"),
            &w.eva_u,
            json!({ "budget": 5 }),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    // sync push update of the masked field is rejected, an echoed null is a no-op
    let op = |changes: Value| json!({ "ops": [{ "op_id": giftkeeper::util::new_id(), "entity": "person", "id": w.eva, "action": "update", "base_version": 1, "base": {}, "changes": changes }] });
    let r = w
        .app
        .post(
            "/api/sync/push",
            &w.eva_u,
            op(json!({ "default_budget": 9 })),
        )
        .await
        .json();
    assert_eq!(r["results"][0]["status"], "rejected", "{r}");
    // and creating a recipient row for oneself with a budget is refused
    let ev2 = w
        .app
        .make_event(&w.root, "Other", "2030-01-01", json!({}))
        .await;
    let r = w
        .app
        .post(
            "/api/event-recipients",
            &w.eva_u,
            json!({ "event_id": ev2, "person_id": w.eva, "budget": 3 }),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        w.app
            .post(
                "/api/event-recipients",
                &w.eva_u,
                json!({ "event_id": ev2, "person_id": w.eva })
            )
            .await
            .status,
        StatusCode::CREATED
    );
    // events keep their (non-masked) budget
    assert_eq!(
        w.app
            .get(&format!("/api/events/{ev2}"), &w.eva_u)
            .await
            .status,
        StatusCode::OK
    );
}

#[tokio::test]
async fn private_note_and_shared_with_are_owner_only_in_every_output() {
    let w = world().await;
    let g = w
        .app
        .make_gift(&w.olga, json!({ "title": "Noted", "private_note": "OWNER-ONLY-NOTE", "visibility": "selected", "shared_with": [w.otto.id()], "recipients": [{ "person_id": w.zoe }] }))
        .await;
    assert_eq!(g["private_note"], "OWNER-ONLY-NOTE");
    assert_eq!(g["shared_with"], json!([w.otto.id()]));
    let id = g["id"].as_str().unwrap();
    for uri in [
        "/api/gifts".to_string(),
        format!("/api/gifts/{id}"),
        "/api/sync/pull".to_string(),
        "/api/export/data.json".to_string(),
        format!("/api/people/{}/summary", w.zoe),
        "/api/gifts?q=OWNER-ONLY".to_string(),
    ] {
        let text = w.app.get(&uri, &w.otto).await.text();
        assert!(!text.contains("OWNER-ONLY-NOTE"), "{uri}");
    }
    assert!(
        w.app
            .get("/api/gifts?q=OWNER-ONLY", &w.otto)
            .await
            .json()
            .as_array()
            .unwrap()
            .is_empty(),
        "search never matches a note the viewer cannot read"
    );
    assert_eq!(
        w.app
            .get("/api/gifts?q=OWNER-ONLY", &w.olga)
            .await
            .json()
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let otto_view = w.app.get(&format!("/api/gifts/{id}"), &w.otto).await.json();
    assert_eq!(otto_view["shared_with"], json!([]));
    assert!(
        w.app
            .get("/api/export/data.json", &w.olga)
            .await
            .text()
            .contains("OWNER-ONLY-NOTE")
    );
}

#[tokio::test]
async fn photo_access_rules() {
    let w = world().await;
    let up = |s: &Session| {
        let w = &w;
        let s = s.clone();
        async move {
            w.app
                .upload("/api/photos", &s, "a.png", &png(30, 20))
                .await
                .json()["id"]
                .as_str()
                .unwrap()
                .to_string()
        }
    };
    // unreferenced → uploader only
    let lone = up(&w.olga).await;
    assert_eq!(
        w.app
            .get(&format!("/api/photos/{lone}"), &w.olga)
            .await
            .status,
        StatusCode::OK
    );
    assert_eq!(
        w.app
            .get(&format!("/api/photos/{lone}"), &w.otto)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    // used by a person → every user
    w.app
        .ok(
            "PATCH",
            &format!("/api/people/{}", w.mia),
            &w.olga,
            Some(json!({ "photo_id": lone })),
            200,
        )
        .await;
    assert_eq!(
        w.app
            .get(&format!("/api/photos/{lone}"), &w.eva_u)
            .await
            .status,
        StatusCode::OK
    );
    // used by a gift → only when the gift is visible
    let gp = up(&w.olga).await;
    let g = w
        .app
        .make_gift(
            &w.olga,
            json!({ "title": "With photo", "photo_id": gp, "visibility": "private" }),
        )
        .await;
    assert_eq!(
        w.app
            .get(&format!("/api/photos/{gp}"), &w.olga)
            .await
            .status,
        StatusCode::OK
    );
    assert_eq!(
        w.app
            .get(&format!("/api/photos/{gp}"), &w.otto)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    w.app
        .ok(
            "PATCH",
            &format!("/api/gifts/{}", g["id"].as_str().unwrap()),
            &w.olga,
            Some(json!({ "visibility": "shared" })),
            200,
        )
        .await;
    assert_eq!(
        w.app
            .get(&format!("/api/photos/{gp}"), &w.otto)
            .await
            .status,
        StatusCode::OK
    );
    // deleting the gift makes the photo unreferenced again → uploader only
    w.app
        .ok(
            "DELETE",
            &format!("/api/gifts/{}", g["id"].as_str().unwrap()),
            &w.olga,
            None,
            204,
        )
        .await;
    assert_eq!(
        w.app
            .get(&format!("/api/photos/{gp}"), &w.otto)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        w.app
            .get(&format!("/api/photos/{gp}"), &w.olga)
            .await
            .status,
        StatusCode::OK
    );
}
