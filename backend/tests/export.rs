mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::{Value, json};

#[tokio::test]
async fn csv_export_format_and_injection_protection() {
    let app = TestApp::new().await;
    let admin = app.setup_admin().await;
    let ev = app
        .make_event(&admin, "Yule; \"2026\"", "2026-12-21", json!({}))
        .await;
    let eva = app.make_person(&admin, "Eva").await;
    let adam = app.make_person(&admin, "Adam").await;
    app.make_gift(
        &admin,
        json!({ "title": "=HYPERLINK(\"http://evil\")", "event_id": ev, "estimated_price": 123450, "actual_price": 100000, "shipping_cost": 5, "refunded_amount": 0, "status": "ordered", "payment_status": "paid",
                "store": "+cmd", "category": "@sum", "hiding_place": "-1+1", "url": "https://example.com/a", "order_number": "A1", "expected_delivery_at": "2026-12-10",
                "recipients": [{ "person_id": eva }, { "person_id": adam }], "private_note": "never exported to csv" }),
    )
    .await;
    app.make_gift(
        &admin,
        json!({ "title": "Plain; with semicolon\nand newline", "recipients": [] }),
    )
    .await;
    let r = app.get("/api/export/gifts.csv", &admin).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(
        r.headers.get("content-type").unwrap(),
        "text/csv; charset=utf-8"
    );
    assert_eq!(&r.bytes[0..3], &[0xEF, 0xBB, 0xBF], "UTF-8 BOM");
    let mut rdr = csv::ReaderBuilder::new()
        .delimiter(b';')
        .from_reader(&r.bytes[3..]);
    let headers: Vec<String> = rdr.headers().unwrap().iter().map(str::to_string).collect();
    assert_eq!(
        headers,
        [
            "title",
            "status",
            "event",
            "date",
            "recipients",
            "category",
            "priority",
            "estimated",
            "actual",
            "shipping",
            "refunded",
            "payment_status",
            "store",
            "url",
            "order_number",
            "expected_delivery_at",
            "delivered_at",
            "hiding_place"
        ]
    );
    let rows: Vec<csv::StringRecord> = rdr.records().map(Result::unwrap).collect();
    assert_eq!(rows.len(), 2);
    let injected = rows.iter().find(|r| r[0].contains("HYPERLINK")).unwrap();
    assert_eq!(&injected[0], "'=HYPERLINK(\"http://evil\")");
    assert_eq!(
        (&injected[1], &injected[2], &injected[3], &injected[4]),
        ("ordered", "Yule; \"2026\"", "2026-12-21", "Adam, Eva")
    );
    assert_eq!(
        (
            &injected[5],
            &injected[7],
            &injected[8],
            &injected[9],
            &injected[10]
        ),
        ("'@sum", "1234,50", "1000,00", "0,05", "0,00")
    );
    assert_eq!((&injected[12], &injected[17]), ("'+cmd", "'-1+1"));
    assert_eq!(
        (&injected[13], &injected[14], &injected[15]),
        ("https://example.com/a", "A1", "2026-12-10")
    );
    let plain = rows.iter().find(|r| r[0].starts_with("Plain")).unwrap();
    assert_eq!(&plain[0], "Plain; with semicolon\nand newline");
    assert_eq!(
        (&plain[7], &plain[8]),
        ("", ""),
        "missing money stays empty"
    );
    assert!(!String::from_utf8_lossy(&r.bytes).contains("never exported"));
    // filters apply to the export
    let r = app
        .get("/api/export/gifts.csv?status=ordered", &admin)
        .await;
    assert_eq!(
        csv::ReaderBuilder::new()
            .delimiter(b';')
            .from_reader(&r.bytes[3..])
            .records()
            .count(),
        1
    );
}

#[tokio::test]
async fn json_export_and_import_round_trip() {
    let src = TestApp::new().await;
    let admin = src.setup_admin().await;
    let anna = src.make_user(&admin, "anna", "member", None).await;
    let season = src
        .ok(
            "POST",
            "/api/seasons",
            &admin,
            Some(json!({ "name": "S", "year": 2026, "budget": 100 })),
            201,
        )
        .await["id"]
        .as_str()
        .unwrap()
        .to_string();
    let eva = src.make_person(&admin, "Eva").await;
    let ev = src
        .make_event(&admin, "Yule", "2026-12-21", json!({ "season_id": season }))
        .await;
    src.add_recipient(&admin, &ev, &eva, Some(500)).await;
    src.ok(
        "PUT",
        "/api/year-budgets/2026",
        &admin,
        Some(json!({ "budget": 9999 })),
        200,
    )
    .await;
    let own = src.make_gift(&admin, json!({ "title": "Mine", "event_id": ev, "estimated_price": 1000, "recipients": [{ "person_id": eva }], "private_note": "my secret" })).await;
    src.make_gift(&anna, json!({ "title": "Anna's", "event_id": ev, "private_note": "anna secret", "visibility": "private" })).await;
    src.make_gift(
        &anna,
        json!({ "title": "Anna shared", "private_note": "anna note 2" }),
    )
    .await;

    let export = src.get("/api/export/data.json", &admin).await;
    assert_eq!(export.status, StatusCode::OK);
    let doc = export.json();
    assert_eq!(
        (doc["format"].as_str(), doc["version"].as_i64()),
        (Some("giftkeeper-export"), Some(1))
    );
    assert!(doc["exported_at"].is_string());
    let titles: Vec<&str> = doc["gifts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["title"].as_str().unwrap())
        .collect();
    assert!(
        titles.contains(&"Mine") && titles.contains(&"Anna shared") && !titles.contains(&"Anna's"),
        "private gifts of others are not exported: {titles:?}"
    );
    let text = export.text();
    assert!(
        text.contains("my secret")
            && !text.contains("anna secret")
            && !text.contains("anna note 2"),
        "private notes only for own gifts"
    );
    assert_eq!(doc["year_budgets"][0]["budget"], 9999);
    for k in ["groups", "people", "seasons", "events", "event_recipients"] {
        assert!(doc[k].is_array(), "{k}");
    }

    // import into a fresh instance: records created, importer owns the gifts
    let dst = TestApp::new().await;
    let importer = dst.setup_admin().await;
    // the builtin groups already exist there → skipped, everything else created
    let r = dst
        .post("/api/import/data.json", &importer, doc.clone())
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let counts = r.json();
    assert_eq!(counts["skipped"], 3, "{counts}");
    assert_eq!(counts["updated"], 0);
    assert_eq!(
        counts["created"],
        1 + 1 + 1 + 1 + 2 + 1,
        "person, season, event, recipient, 2 gifts, year budget"
    );
    let gifts = dst.get("/api/gifts", &importer).await.json();
    assert_eq!(gifts.as_array().unwrap().len(), 2);
    assert!(
        gifts
            .as_array()
            .unwrap()
            .iter()
            .all(|g| g["owner_id"] == importer.id().as_str())
    );
    let mine = gifts
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["title"] == "Mine")
        .unwrap();
    assert_eq!(mine["private_note"], "my secret");
    assert_eq!(mine["recipients"][0]["person_id"], eva.as_str());
    assert_eq!(mine["id"], own["id"], "ids are preserved");
    assert_eq!(
        dst.get("/api/year-budgets", &importer).await.json(),
        json!([{ "year": 2026, "budget": 9999 }])
    );
    assert_eq!(
        dst.get(&format!("/api/events/{ev}"), &importer)
            .await
            .json()["season_id"],
        season.as_str()
    );

    // idempotent: second import changes nothing
    let r = dst
        .post("/api/import/data.json", &importer, doc.clone())
        .await
        .json();
    assert_eq!(
        (r["created"].as_i64(), r["updated"].as_i64()),
        (Some(0), Some(0)),
        "{r}"
    );
    // newer updated_at wins, older does not
    let mut newer = doc.clone();
    let person = newer["people"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|p| p["id"] == eva.as_str())
        .unwrap();
    person["nickname"] = json!("Imported nick");
    person["updated_at"] = json!("2999-01-01T00:00:00.000Z");
    let r = dst
        .post("/api/import/data.json", &importer, newer)
        .await
        .json();
    assert_eq!(r["updated"], 1, "{r}");
    assert_eq!(
        dst.get(&format!("/api/people/{eva}"), &importer)
            .await
            .json()["nickname"],
        "Imported nick"
    );
    let mut older = doc.clone();
    let person = older["people"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|p| p["id"] == eva.as_str())
        .unwrap();
    person["nickname"] = json!("Stale");
    person["updated_at"] = json!("2000-01-01T00:00:00.000Z");
    dst.post("/api/import/data.json", &importer, older).await;
    assert_eq!(
        dst.get(&format!("/api/people/{eva}"), &importer)
            .await
            .json()["nickname"],
        "Imported nick"
    );

    // invalid records are skipped, valid ones still imported; wrong documents are refused
    let mut mixed = json!({ "format": "giftkeeper-export", "version": 1, "people": [{ "id": giftkeeper::util::new_id(), "name": "" }, { "id": giftkeeper::util::new_id(), "name": "Valid" }, "junk"] });
    let r = dst
        .post("/api/import/data.json", &importer, mixed.clone())
        .await
        .json();
    assert_eq!(
        (r["created"].as_i64(), r["skipped"].as_i64()),
        (Some(1), Some(2))
    );
    mixed["version"] = json!(2);
    assert_eq!(
        dst.post("/api/import/data.json", &importer, mixed)
            .await
            .status,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        dst.post("/api/import/data.json", &importer, json!({ "hello": 1 }))
            .await
            .status,
        StatusCode::BAD_REQUEST
    );
    let _: Value = Value::Null;
}

#[tokio::test]
async fn import_cannot_touch_hidden_or_foreign_gifts() {
    let app = TestApp::new().await;
    let admin = app.setup_admin().await;
    let eva = app.make_person(&admin, "Eva").await;
    let eva_u = app.make_user(&admin, "eva_u", "member", Some(&eva)).await;
    let hidden = app
        .make_gift(
            &admin,
            json!({ "title": "For Eva", "recipients": [{ "person_id": eva }] }),
        )
        .await;
    let forged = json!({ "format": "giftkeeper-export", "version": 1, "gifts": [{ "id": hidden["id"], "title": "HACKED", "updated_at": "2999-01-01T00:00:00.000Z", "visibility": "shared" }] });
    let r = app
        .post("/api/import/data.json", &eva_u, forged)
        .await
        .json();
    assert_eq!(
        (
            r["created"].as_i64(),
            r["updated"].as_i64(),
            r["skipped"].as_i64()
        ),
        (Some(0), Some(0), Some(1))
    );
    assert_eq!(
        app.get(
            &format!("/api/gifts/{}", hidden["id"].as_str().unwrap()),
            &admin
        )
        .await
        .json()["title"],
        "For Eva"
    );
    // a visible foreign gift: ordinary fields can be updated, owner-only changes are skipped
    let other = app.make_gift(&admin, json!({ "title": "Foreign" })).await;
    let forged = json!({ "format": "giftkeeper-export", "version": 1, "gifts": [{ "id": other["id"], "title": "Edited", "visibility": "private", "updated_at": "2999-01-01T00:00:00.000Z" }] });
    let r = app
        .post("/api/import/data.json", &eva_u, forged)
        .await
        .json();
    assert_eq!(r["skipped"], 1);
    assert_eq!(
        app.get(
            &format!("/api/gifts/{}", other["id"].as_str().unwrap()),
            &admin
        )
        .await
        .json()["title"],
        "Foreign"
    );
}
