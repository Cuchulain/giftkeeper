mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::{Value, json};

fn op(
    entity: &str,
    id: &str,
    action: &str,
    base_version: Option<i64>,
    base: Value,
    changes: Value,
) -> Value {
    json!({ "op_id": giftkeeper::util::new_id(), "entity": entity, "id": id, "action": action, "base_version": base_version, "base": base, "changes": changes })
}

async fn push(app: &TestApp, s: &Session, ops: Vec<Value>) -> Value {
    let r = app.post("/api/sync/push", s, json!({ "ops": ops })).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    r.json()
}

fn status(r: &Value, i: usize) -> &str {
    r["results"][i]["status"].as_str().unwrap()
}

async fn count(app: &TestApp, table: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT COUNT(*) FROM {table} WHERE deleted_at IS NULL"
    )))
    .fetch_one(&app.state.pool)
    .await
    .unwrap()
}

#[tokio::test]
async fn pull_full_snapshot_and_deltas_with_tombstones() {
    let app = TestApp::new().await;
    let admin = app.setup_admin().await;
    let eva = app.make_person(&admin, "Eva").await;
    let ev = app
        .make_event(&admin, "Yule", "2026-12-21", json!({}))
        .await;
    let rec = app.add_recipient(&admin, &ev, &eva, Some(100)).await;
    let gift = app
        .make_gift(
            &admin,
            json!({ "title": "Book", "event_id": ev, "recipients": [{ "person_id": eva }] }),
        )
        .await;

    let full = app.get("/api/sync/pull", &admin).await.json();
    assert_eq!(full["full"], true);
    assert_eq!(full["changes"]["group"].as_array().unwrap().len(), 3);
    assert_eq!(full["changes"]["person"].as_array().unwrap().len(), 1);
    assert_eq!(full["changes"]["gift"].as_array().unwrap().len(), 1);
    assert_eq!(full["gift_ids"], json!([gift["id"]]));
    assert_eq!(full["deleted"]["person"], json!([]));
    let cursor = full["cursor"].as_str().unwrap().to_string();
    assert!(
        cursor.parse::<i64>().is_err(),
        "the cursor is opaque, not a number"
    );
    // `since=0` and absent `since` are the same full snapshot
    assert_eq!(
        app.get("/api/sync/pull?since=0", &admin).await.json()["full"],
        true
    );

    // nothing changed → empty delta, same cursor
    let none = app
        .get(&format!("/api/sync/pull?since={cursor}"), &admin)
        .await
        .json();
    assert_eq!(none["full"], false);
    assert!(none["cursor"].is_string());
    assert!(
        none["changes"]
            .as_object()
            .unwrap()
            .values()
            .all(|v| v.as_array().unwrap().is_empty())
    );
    assert_eq!(
        none["gift_ids"], full["gift_ids"],
        "the manifest is always complete"
    );

    // edits show up as changes, deletes as tombstones
    app.ok(
        "PATCH",
        &format!("/api/people/{eva}"),
        &admin,
        Some(json!({ "nickname": "E" })),
        200,
    )
    .await;
    app.ok(
        "DELETE",
        &format!("/api/event-recipients/{}", rec["id"].as_str().unwrap()),
        &admin,
        None,
        204,
    )
    .await;
    let d = app
        .get(&format!("/api/sync/pull?since={cursor}"), &admin)
        .await
        .json();
    assert_eq!(d["changes"]["person"][0]["nickname"], "E");
    assert_eq!(d["deleted"]["event_recipient"], json!([rec["id"]]));
    assert_eq!(d["deleted"]["person"], json!([]));
    let c2 = d["cursor"].as_str().unwrap().to_string();

    app.ok("DELETE", &format!("/api/events/{ev}"), &admin, None, 204)
        .await;
    app.ok("DELETE", &format!("/api/people/{eva}"), &admin, None, 204)
        .await;
    let d = app
        .get(&format!("/api/sync/pull?since={c2}"), &admin)
        .await
        .json();
    assert_eq!(d["deleted"]["event"], json!([ev]));
    assert_eq!(d["deleted"]["person"], json!([eva]));
    assert_eq!(
        d["changes"]["gift"].as_array().unwrap().len(),
        1,
        "gift detached from the deleted event is re-synced"
    );
    assert!(d["changes"]["gift"][0]["event_id"].is_null());
    // gift deletion: no tombstone list, the id just disappears from the manifest
    app.ok(
        "DELETE",
        &format!("/api/gifts/{}", gift["id"].as_str().unwrap()),
        &admin,
        None,
        204,
    )
    .await;
    let d = app
        .get(
            &format!("/api/sync/pull?since={}", d["cursor"].as_str().unwrap()),
            &admin,
        )
        .await
        .json();
    assert_eq!(d["gift_ids"], json!([]));
    assert!(d["deleted"].get("gift").is_none());
    // a fresh full pull has neither the records nor tombstones
    let full = app.get("/api/sync/pull", &admin).await.json();
    assert_eq!(full["changes"]["person"], json!([]));
    assert_eq!(full["deleted"]["person"], json!([]));
}

#[tokio::test]
async fn cursor_round_trip_and_invalid_cursors_give_a_full_snapshot() {
    let app = TestApp::new().await;
    let admin = app.setup_admin().await;
    let anna = app.make_user(&admin, "anna", "member", None).await;
    app.make_person(&admin, "Eva").await;
    let first = app.get("/api/sync/pull", &admin).await.json();
    let cursor = first["cursor"].as_str().unwrap().to_string();
    // issued cursors are random: two pulls of the same state differ
    let again = app.get("/api/sync/pull", &admin).await.json();
    assert_ne!(again["cursor"].as_str().unwrap(), cursor);
    // round trip: a delta pull with it is not full and empty
    let delta = app
        .get(&format!("/api/sync/pull?since={cursor}"), &admin)
        .await
        .json();
    assert_eq!(delta["full"], false);
    assert_eq!(delta["changes"]["person"], json!([]));
    app.make_person(&admin, "Adam").await;
    let delta = app
        .get(&format!("/api/sync/pull?since={cursor}"), &admin)
        .await
        .json();
    assert_eq!(delta["changes"]["person"].as_array().unwrap().len(), 1);
    // garbage, empty, numeric, tampered and another user's cursors → full snapshot
    let mut tampered = cursor.clone().into_bytes();
    tampered[10] = if tampered[10] == b'0' { b'1' } else { b'0' };
    let tampered = String::from_utf8(tampered).unwrap();
    for bad in ["", "abc", "0", "5", "not%20a%20cursor", &tampered] {
        let r = app
            .get(&format!("/api/sync/pull?since={bad}"), &admin)
            .await;
        assert_eq!(r.status, StatusCode::OK, "{bad}");
        assert_eq!(r.json()["full"], true, "{bad}");
        assert_eq!(
            r.json()["changes"]["person"].as_array().unwrap().len(),
            2,
            "{bad}"
        );
    }
    assert_eq!(
        app.get(&format!("/api/sync/pull?since={cursor}"), &anna)
            .await
            .json()["full"],
        true
    );
    // a cursor from before a restart (old key) → full snapshot
    let app = app.restart().await;
    let admin = app.login_ok("admin").await;
    let r = app
        .get(&format!("/api/sync/pull?since={cursor}"), &admin)
        .await
        .json();
    assert_eq!(r["full"], true);
    assert_eq!(r["changes"]["person"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn hidden_gift_writes_are_invisible_in_the_pull_output() {
    let app = TestApp::new().await;
    let admin = app.setup_admin().await;
    let eva = app.make_person(&admin, "Eva").await;
    let eva_u = app.make_user(&admin, "eva_u", "member", Some(&eva)).await;
    app.make_gift(&admin, json!({ "title": "Visible" })).await;
    let c0 = app.get("/api/sync/pull", &eva_u).await.json()["cursor"]
        .as_str()
        .unwrap()
        .to_string();
    // several writes the viewer must not be able to observe
    let hidden = app
        .make_gift(
            &admin,
            json!({ "title": "Hidden", "recipients": [{ "person_id": eva }] }),
        )
        .await;
    let hid = hidden["id"].as_str().unwrap();
    for i in 0..3 {
        app.ok(
            "PATCH",
            &format!("/api/gifts/{hid}"),
            &admin,
            Some(json!({ "store": format!("s{i}") })),
            200,
        )
        .await;
    }
    let normalise = |mut v: Value| {
        v.as_object_mut().unwrap().remove("cursor");
        v
    };
    let delta = app
        .get(&format!("/api/sync/pull?since={c0}"), &eva_u)
        .await
        .json();
    assert!(delta["cursor"].as_str().unwrap().parse::<u64>().is_err());
    let empty = app
        .get(&format!("/api/sync/pull?since={c0}"), &eva_u)
        .await
        .json();
    assert_eq!(normalise(delta.clone()), normalise(empty));
    assert_eq!(delta["changes"]["gift"], json!([]));
    assert!(!delta.to_string().contains("Hidden"));
    // the full snapshot equals the one from before the hidden writes (except the cursor)
    let full_after = app.get("/api/sync/pull", &eva_u).await.json();
    let hid_before = delta["gift_ids"].clone();
    assert_eq!(full_after["gift_ids"], hid_before);
    // no record JSON carries seq / deleted_at
    for rec in [
        "group",
        "person",
        "season",
        "event",
        "event_recipient",
        "gift",
    ] {
        for r in full_after["changes"][rec].as_array().unwrap() {
            assert!(
                r.get("seq").is_none() && r.get("deleted_at").is_none(),
                "{rec}: {r}"
            );
        }
    }
}

#[tokio::test]
async fn push_create_update_delete_and_idempotency() {
    let app = TestApp::new().await;
    let admin = app.setup_admin().await;
    let pid = giftkeeper::util::new_id();
    let gid = giftkeeper::util::new_id();
    let create_person = op(
        "person",
        &pid,
        "create",
        None,
        json!({}),
        json!({ "name": "Offline Eva", "default_budget": 5000 }),
    );
    let create_gift = op(
        "gift",
        &gid,
        "create",
        None,
        json!({}),
        json!({ "title": "Offline gift", "recipients": [{ "person_id": pid }], "estimated_price": 1000 }),
    );
    let r = push(
        &app,
        &admin,
        vec![create_person.clone(), create_gift.clone()],
    )
    .await;
    assert_eq!(
        (status(&r, 0), status(&r, 1)),
        ("applied", "applied"),
        "{r}"
    );
    assert_eq!(r["results"][0]["record"]["id"], pid.as_str());
    assert_eq!(
        r["results"][1]["record"]["recipients"][0]["person_id"],
        pid.as_str()
    );
    assert!(r.get("cursor").is_none(), "push returns results only");
    assert_eq!(r["results"][0]["op_id"], create_person["op_id"]);

    // same op twice → duplicate, one record, no new version
    let again = push(
        &app,
        &admin,
        vec![create_person.clone(), create_gift.clone()],
    )
    .await;
    assert_eq!(
        (status(&again, 0), status(&again, 1)),
        ("duplicate", "duplicate")
    );
    assert_eq!(again["results"][0]["record"]["version"], 1);
    assert_eq!(
        (count(&app, "people").await, count(&app, "gifts").await),
        (1, 1)
    );
    let history: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM gift_status_history")
        .fetch_one(&app.state.pool)
        .await
        .unwrap();
    assert_eq!(history, 1);

    // a retried create with a *new* op id (client lost the response and re-queued) does not duplicate
    let retry = op(
        "person",
        &pid,
        "create",
        None,
        json!({}),
        json!({ "name": "Offline Eva", "default_budget": 5000 }),
    );
    let r = push(&app, &admin, vec![retry]).await;
    assert_eq!(status(&r, 0), "applied");
    assert_eq!(count(&app, "people").await, 1);
    assert_eq!(
        r["results"][0]["record"]["version"], 1,
        "identical content: no new version"
    );

    // update at the current version applies; the result carries the new record
    let u = op(
        "gift",
        &gid,
        "update",
        Some(1),
        json!({ "title": "Offline gift" }),
        json!({ "title": "Renamed", "status": "selected" }),
    );
    let r = push(&app, &admin, vec![u.clone()]).await;
    assert_eq!(
        (
            status(&r, 0),
            r["results"][0]["record"]["version"].as_i64(),
            r["results"][0]["record"]["title"].as_str()
        ),
        ("applied", Some(2), Some("Renamed"))
    );
    let h: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM gift_status_history")
        .fetch_one(&app.state.pool)
        .await
        .unwrap();
    assert_eq!(h, 2, "status changes through sync are recorded");
    // replaying the update later (after more edits) is still a duplicate and changes nothing
    app.ok(
        "PATCH",
        &format!("/api/gifts/{gid}"),
        &admin,
        Some(json!({ "title": "Edited online" })),
        200,
    )
    .await;
    let r = push(&app, &admin, vec![u]).await;
    assert_eq!(status(&r, 0), "duplicate");
    assert_eq!(
        app.get(&format!("/api/gifts/{gid}"), &admin).await.json()["title"],
        "Edited online"
    );

    // delete + idempotent delete
    let del = op("gift", &gid, "delete", None, json!({}), json!({}));
    let r = push(
        &app,
        &admin,
        vec![del, op("gift", &gid, "delete", None, json!({}), json!({}))],
    )
    .await;
    assert_eq!((status(&r, 0), status(&r, 1)), ("applied", "applied"));
    assert_eq!(count(&app, "gifts").await, 0);
    // updating a deleted record is rejected
    let r = push(
        &app,
        &admin,
        vec![op(
            "gift",
            &gid,
            "update",
            Some(2),
            json!({}),
            json!({ "title": "zombie" }),
        )],
    )
    .await;
    assert_eq!(
        (status(&r, 0), r["results"][0]["error"]["error"].as_str()),
        ("rejected", Some("not_found"))
    );
    // re-creating a deleted id is refused
    let r = push(
        &app,
        &admin,
        vec![op(
            "gift",
            &gid,
            "create",
            None,
            json!({}),
            json!({ "title": "again" }),
        )],
    )
    .await;
    assert_eq!(
        (status(&r, 0), r["results"][0]["error"]["error"].as_str()),
        ("rejected", Some("conflict"))
    );
    // deleting something that never existed is a no-op success
    let r = push(
        &app,
        &admin,
        vec![op(
            "person",
            &giftkeeper::util::new_id(),
            "delete",
            None,
            json!({}),
            json!({}),
        )],
    )
    .await;
    assert_eq!(status(&r, 0), "applied");
}

#[tokio::test]
async fn concurrent_edits_of_different_fields_merge() {
    let app = TestApp::new().await;
    let admin = app.setup_admin().await;
    let anna = app.make_user(&admin, "anna", "member", None).await;
    let g = app
        .make_gift(
            &admin,
            json!({ "title": "Shared edit", "store": "Old", "estimated_price": 1000 }),
        )
        .await;
    let id = g["id"].as_str().unwrap().to_string();
    // both clients start from version 1; admin changes the store online first
    app.ok(
        "PATCH",
        &format!("/api/gifts/{id}"),
        &admin,
        Some(json!({ "store": "New store" })),
        200,
    )
    .await;
    // anna's offline edit of other fields (stale base_version 1)
    let r = push(
        &app,
        &anna,
        vec![op(
            "gift",
            &id,
            "update",
            Some(1),
            json!({ "estimated_price": 1000, "category": null }),
            json!({ "estimated_price": 2500, "category": "toys" }),
        )],
    )
    .await;
    assert_eq!(status(&r, 0), "applied", "{r}");
    let rec = &r["results"][0]["record"];
    assert_eq!(
        (
            rec["store"].as_str(),
            rec["estimated_price"].as_i64(),
            rec["category"].as_str(),
            rec["version"].as_i64()
        ),
        (Some("New store"), Some(2500), Some("toys"), Some(3))
    );
    // the same value on both sides is not a conflict either
    let r = push(
        &app,
        &anna,
        vec![op(
            "gift",
            &id,
            "update",
            Some(1),
            json!({ "store": "Old" }),
            json!({ "store": "New store" }),
        )],
    )
    .await;
    assert_eq!(status(&r, 0), "applied");
    assert_eq!(
        r["results"][0]["record"]["version"], 3,
        "nothing to change → no version bump"
    );
}

#[tokio::test]
async fn same_field_edits_conflict_and_apply_nothing_until_resolved() {
    let app = TestApp::new().await;
    let admin = app.setup_admin().await;
    let anna = app.make_user(&admin, "anna", "member", None).await;
    let g = app
        .make_gift(
            &admin,
            json!({ "title": "Contested", "store": "Old", "category": "a" }),
        )
        .await;
    let id = g["id"].as_str().unwrap().to_string();
    app.ok(
        "PATCH",
        &format!("/api/gifts/{id}"),
        &admin,
        Some(json!({ "store": "Admin store" })),
        200,
    )
    .await;

    let conflicting = op(
        "gift",
        &id,
        "update",
        Some(1),
        json!({ "store": "Old", "category": "a" }),
        json!({ "store": "Anna store", "category": "b" }),
    );
    let r = push(&app, &anna, vec![conflicting.clone()]).await;
    assert_eq!(status(&r, 0), "conflict", "{r}");
    let c = &r["results"][0];
    assert_eq!(
        c["conflicts"],
        json!([{ "field": "store", "base": "Old", "mine": "Anna store", "theirs": "Admin store" }])
    );
    assert_eq!(
        (
            c["record"]["version"].as_i64(),
            c["record"]["store"].as_str(),
            c["record"]["category"].as_str()
        ),
        (Some(2), Some("Admin store"), Some("a"))
    );
    let now = app.get(&format!("/api/gifts/{id}"), &admin).await.json();
    assert_eq!(
        (
            now["version"].as_i64(),
            now["store"].as_str(),
            now["category"].as_str()
        ),
        (Some(2), Some("Admin store"), Some("a")),
        "nothing applied, not even the non-conflicting field"
    );

    // the conflict result is stored: a retry returns it as duplicate without applying anything
    let dup = push(&app, &anna, vec![conflicting]).await;
    assert_eq!(status(&dup, 0), "duplicate");
    assert_eq!(dup["results"][0]["conflicts"].as_array().unwrap().len(), 1);

    // resolution: new op based on the server version, mine wins
    let resolve = op(
        "gift",
        &id,
        "update",
        Some(2),
        json!({ "store": "Admin store", "category": "a" }),
        json!({ "store": "Anna store", "category": "b" }),
    );
    let r = push(&app, &anna, vec![resolve]).await;
    assert_eq!(status(&r, 0), "applied");
    assert_eq!(
        (
            r["results"][0]["record"]["store"].as_str(),
            r["results"][0]["record"]["category"].as_str(),
            r["results"][0]["record"]["version"].as_i64()
        ),
        (Some("Anna store"), Some("b"), Some(3))
    );

    // collections are compared as whole values
    let eva = app.make_person(&admin, "Eva").await;
    let adam = app.make_person(&admin, "Adam").await;
    let zoe = app.make_person(&admin, "Zoe").await;
    app.ok(
        "PATCH",
        &format!("/api/gifts/{id}"),
        &admin,
        Some(json!({ "recipients": [{ "person_id": eva }] })),
        200,
    )
    .await; // v4
    let r = push(
        &app,
        &anna,
        vec![op(
            "gift",
            &id,
            "update",
            Some(3),
            json!({ "recipients": [] }),
            json!({ "recipients": [{ "person_id": adam }] }),
        )],
    )
    .await;
    assert_eq!(status(&r, 0), "conflict");
    assert_eq!(r["results"][0]["conflicts"][0]["field"], "recipients");
    // equal sets in a different order are not a conflict
    app.ok(
        "PATCH",
        &format!("/api/gifts/{id}"),
        &admin,
        Some(json!({ "recipients": [{ "person_id": eva }, { "person_id": zoe }] })),
        200,
    )
    .await;
    let r = push(
        &app,
        &anna,
        vec![op(
            "gift",
            &id,
            "update",
            Some(3),
            json!({ "recipients": [] }),
            json!({ "recipients": [{ "person_id": zoe }, { "person_id": eva }] }),
        )],
    )
    .await;
    assert_eq!(status(&r, 0), "applied");
}

#[tokio::test]
async fn delete_conflicts_when_server_changed_after_base_version() {
    let app = TestApp::new().await;
    let admin = app.setup_admin().await;
    let eva = app.make_person(&admin, "Eva").await;
    app.ok(
        "PATCH",
        &format!("/api/people/{eva}"),
        &admin,
        Some(json!({ "nickname": "changed" })),
        200,
    )
    .await;
    let r = push(
        &app,
        &admin,
        vec![op("person", &eva, "delete", Some(1), json!({}), json!({}))],
    )
    .await;
    assert_eq!(status(&r, 0), "conflict");
    assert_eq!(r["results"][0]["conflicts"], json!([]));
    assert_eq!(r["results"][0]["record"]["nickname"], "changed");
    assert_eq!(count(&app, "people").await, 1);
    let r = push(
        &app,
        &admin,
        vec![op("person", &eva, "delete", Some(2), json!({}), json!({}))],
    )
    .await;
    assert_eq!(status(&r, 0), "applied");
    assert_eq!(count(&app, "people").await, 0);
}

#[tokio::test]
async fn invalid_ops_are_rejected_individually_and_limits_apply() {
    let app = TestApp::new().await;
    let admin = app.setup_admin().await;
    let anna = app.make_user(&admin, "anna", "member", None).await;
    let pid = giftkeeper::util::new_id();
    let ops = vec![
        op(
            "person",
            &pid,
            "create",
            None,
            json!({}),
            json!({ "name": "" }),
        ),
        op(
            "person",
            &pid,
            "create",
            None,
            json!({}),
            json!({ "name": "Valid", "bogus": 1 }),
        ),
        op("nonsense", &pid, "create", None, json!({}), json!({})),
        op(
            "person",
            "not-a-uuid",
            "create",
            None,
            json!({}),
            json!({ "name": "x" }),
        ),
        op("person", &pid, "explode", None, json!({}), json!({})),
        op(
            "person",
            &pid,
            "create",
            None,
            json!({}),
            json!({ "name": "Good" }),
        ),
        json!({ "op_id": "nope", "entity": "person", "id": pid, "action": "create", "changes": {} }),
    ];
    let r = push(&app, &admin, ops).await;
    let st: Vec<&str> = (0..7).map(|i| status(&r, i)).collect();
    assert_eq!(
        st,
        vec![
            "rejected", "rejected", "rejected", "rejected", "rejected", "applied", "rejected"
        ],
        "{r}"
    );
    assert_eq!(r["results"][0]["error"]["error"], "validation");
    assert_eq!(r["results"][0]["error"]["fields"]["name"], "required");
    assert_eq!(
        r["results"][1]["error"]["fields"]["bogus"],
        "forbidden_field"
    );
    assert_eq!(
        count(&app, "people").await,
        1,
        "other ops are unaffected by rejected ones"
    );
    // a rejected op is not stored: after fixing the cause the same op_id can apply
    let fixed = op(
        "person",
        &giftkeeper::util::new_id(),
        "create",
        None,
        json!({}),
        json!({ "name": "" }),
    );
    assert_eq!(
        status(&push(&app, &admin, vec![fixed.clone()]).await, 0),
        "rejected"
    );
    let mut ok_op = fixed.clone();
    ok_op["changes"] = json!({ "name": "Now fine" });
    assert_eq!(status(&push(&app, &admin, vec![ok_op]).await, 0), "applied");

    // op ids belong to the user who sent them
    let shared_op = op(
        "person",
        &giftkeeper::util::new_id(),
        "create",
        None,
        json!({}),
        json!({ "name": "Mine" }),
    );
    assert_eq!(
        status(&push(&app, &admin, vec![shared_op.clone()]).await, 0),
        "applied"
    );
    let r = push(&app, &anna, vec![shared_op]).await;
    assert_eq!(
        (status(&r, 0), r["results"][0]["error"]["error"].as_str()),
        ("rejected", Some("conflict"))
    );

    // owner-only gift fields through sync
    let g = app.make_gift(&admin, json!({ "title": "Owned" })).await;
    let gid = g["id"].as_str().unwrap();
    let r = push(
        &app,
        &anna,
        vec![op(
            "gift",
            gid,
            "update",
            Some(1),
            json!({ "visibility": "shared" }),
            json!({ "visibility": "private" }),
        )],
    )
    .await;
    assert_eq!(
        (status(&r, 0), r["results"][0]["error"]["error"].as_str()),
        ("rejected", Some("forbidden"))
    );
    let r = push(
        &app,
        &anna,
        vec![op("gift", gid, "delete", None, json!({}), json!({}))],
    )
    .await;
    assert_eq!(
        (status(&r, 0), r["results"][0]["error"]["error"].as_str()),
        ("rejected", Some("forbidden"))
    );

    // at most 500 ops per request
    let many: Vec<Value> = (0..501)
        .map(|_| {
            op(
                "person",
                &giftkeeper::util::new_id(),
                "create",
                None,
                json!({}),
                json!({ "name": "x" }),
            )
        })
        .collect();
    let r = app
        .post("/api/sync/push", &admin, json!({ "ops": many }))
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(count(&app, "people").await, 3);
    let max: Vec<Value> = (0..500)
        .map(|_| {
            op(
                "person",
                &giftkeeper::util::new_id(),
                "create",
                None,
                json!({}),
                json!({ "name": "x" }),
            )
        })
        .collect();
    let r = push(&app, &admin, max).await;
    assert!(
        r["results"]
            .as_array()
            .unwrap()
            .iter()
            .all(|x| x["status"] == "applied")
    );
    assert_eq!(
        app.post("/api/sync/push", &admin, json!({})).await.status,
        StatusCode::BAD_REQUEST
    );
}

#[tokio::test]
async fn offline_gift_creation_with_references_and_event_move() {
    let app = TestApp::new().await;
    let admin = app.setup_admin().await;
    let (ev1, ev2, pid, gid, rid) = (
        giftkeeper::util::new_id(),
        giftkeeper::util::new_id(),
        giftkeeper::util::new_id(),
        giftkeeper::util::new_id(),
        giftkeeper::util::new_id(),
    );
    let r = push(
        &app,
        &admin,
        vec![
            op("event", &ev1, "create", None, json!({}), json!({ "name": "Yule", "date": "2026-12-21", "kind": "yule" })),
            op("event", &ev2, "create", None, json!({}), json!({ "name": "Christmas", "date": "2026-12-24" })),
            op("person", &pid, "create", None, json!({}), json!({ "name": "Eva" })),
            op("event_recipient", &rid, "create", None, json!({}), json!({ "event_id": ev1, "person_id": pid, "budget": 100 })),
            op("gift", &gid, "create", None, json!({}), json!({ "title": "Offline", "event_id": ev1, "recipients": [{ "person_id": pid }] })),
            op("gift", &gid, "update", Some(1), json!({ "event_id": ev1 }), json!({ "event_id": ev2 })),
        ],
    )
    .await;
    let st: Vec<&str> = (0..6).map(|i| status(&r, i)).collect();
    assert_eq!(st, vec!["applied"; 6], "{r}");
    let g = app.get(&format!("/api/gifts/{gid}"), &admin).await.json();
    assert_eq!(
        (g["event_id"].as_str(), g["version"].as_i64()),
        (Some(ev2.as_str()), Some(2))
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
}
