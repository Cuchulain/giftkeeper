mod common;

use common::*;
use serde_json::json;

#[tokio::test]
async fn admin_changes_currency_to_a_supported_one() {
    let app = TestApp::new().await;
    let admin = app.setup_admin().await;
    let s = app.ok("GET", "/api/settings", &admin, None, 200).await;
    assert_eq!(s["currency"], "CZK");
    assert!(
        s["currencies"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c == "EUR")
    );

    let s = app
        .ok(
            "PATCH",
            "/api/settings",
            &admin,
            Some(json!({ "currency": "EUR" })),
            200,
        )
        .await;
    assert_eq!(s["currency"], "EUR");

    let member = app.make_user(&admin, "eva", "member", None).await;
    let s = app.ok("GET", "/api/settings", &member, None, 200).await;
    assert_eq!(
        s["currency"], "EUR",
        "every user sees the instance currency"
    );
}

#[tokio::test]
async fn currency_outside_the_supported_list_is_rejected() {
    let app = TestApp::new().await;
    let admin = app.setup_admin().await;
    // JPY has no minor unit; XYZ is well-formed but not supported; lowercase is not an ISO code.
    for bad in ["JPY", "XYZ", "eur", "", "EURO"] {
        let r = app
            .patch("/api/settings", &admin, json!({ "currency": bad }))
            .await;
        assert_eq!(r.status.as_u16(), 422, "{bad}: {}", r.text());
        assert_eq!(r.json()["fields"]["currency"], "invalid");
    }
    let s = app.ok("GET", "/api/settings", &admin, None, 200).await;
    assert_eq!(s["currency"], "CZK");
}

#[tokio::test]
async fn members_cannot_change_the_currency() {
    let app = TestApp::new().await;
    let admin = app.setup_admin().await;
    let member = app.make_user(&admin, "eva", "member", None).await;
    let r = app
        .patch("/api/settings", &member, json!({ "currency": "EUR" }))
        .await;
    assert_eq!(r.status.as_u16(), 403, "{}", r.text());
    let s = app.ok("GET", "/api/settings", &admin, None, 200).await;
    assert_eq!(s["currency"], "CZK");
}
