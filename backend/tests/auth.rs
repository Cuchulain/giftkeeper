mod common;

use axum::body::Body;
use axum::http::{Method, StatusCode, header};
use common::*;
use serde_json::json;

#[tokio::test]
async fn migrations_applied_once_and_listed() {
    let app = TestApp::new().await;
    let rows: Vec<(i64, bool)> =
        sqlx::query_as("SELECT version, success FROM _sqlx_migrations ORDER BY version")
            .fetch_all(&app.state.pool)
            .await
            .unwrap();
    let files: Vec<i64> = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/migrations"))
        .unwrap()
        .map(|e| {
            e.unwrap()
                .file_name()
                .to_string_lossy()
                .split('_')
                .next()
                .unwrap()
                .parse::<i64>()
                .unwrap()
        })
        .collect();
    let mut files = files;
    files.sort_unstable();
    assert_eq!(
        rows.iter().map(|r| r.0).collect::<Vec<_>>(),
        files,
        "every migration file is recorded"
    );
    assert!(rows.iter().all(|r| r.1));
    let groups: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM groups")
        .fetch_one(&app.state.pool)
        .await
        .unwrap();
    assert_eq!(groups, 3);

    // Running the migrator again is a no-op.
    giftkeeper::db::MIGRATOR.run(&app.state.pool).await.unwrap();
    let again: Vec<(i64, bool)> =
        sqlx::query_as("SELECT version, success FROM _sqlx_migrations ORDER BY version")
            .fetch_all(&app.state.pool)
            .await
            .unwrap();
    assert_eq!(rows, again);
    // And so is a restart.
    let app = app.restart().await;
    let again: Vec<(i64, bool)> =
        sqlx::query_as("SELECT version, success FROM _sqlx_migrations ORDER BY version")
            .fetch_all(&app.state.pool)
            .await
            .unwrap();
    assert_eq!(rows, again);
}

#[tokio::test]
async fn health_and_setup_flow() {
    let app = TestApp::new().await;
    let r = app.send("GET", "/api/health", None, None).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json()["status"], "ok");
    let r = app.send("GET", "/api/setup", None, None).await;
    assert_eq!(
        r.json(),
        json!({ "needs_setup": true, "token_required": false })
    );

    // validation
    for (body, field) in [
        (
            json!({ "username": "ab", "display_name": "x", "password": PASSWORD }),
            "username",
        ),
        (
            json!({ "username": "bad name", "display_name": "x", "password": PASSWORD }),
            "username",
        ),
        (
            json!({ "username": "admin", "display_name": "x", "password": "short" }),
            "password",
        ),
    ] {
        let r = app.send("POST", "/api/setup", None, Some(body)).await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert!(r.json()["fields"][field].is_string(), "{}", r.text());
    }

    let admin = app.setup_admin().await;
    assert_eq!(admin.user["role"], "admin");
    let r = app.send("GET", "/api/setup", None, None).await;
    assert_eq!(r.json()["needs_setup"], false);
    // second setup is a conflict
    let r = app
        .send(
            "POST",
            "/api/setup",
            None,
            Some(json!({ "username": "other", "display_name": "x", "password": PASSWORD })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert_eq!(r.json()["error"], "conflict");
}

#[tokio::test]
async fn setup_token_is_enforced() {
    let app = TestApp::with_config(|c| c.setup_token = Some("s3cret-token".into())).await;
    assert_eq!(
        app.send("GET", "/api/setup", None, None).await.json()["token_required"],
        true
    );
    let body = |t: Option<&str>| {
        let mut b = json!({ "username": "admin", "display_name": "x", "password": PASSWORD });
        if let Some(t) = t {
            b["setup_token"] = json!(t);
        }
        b
    };
    assert_eq!(
        app.send("POST", "/api/setup", None, Some(body(None)))
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        app.send("POST", "/api/setup", None, Some(body(Some("nope"))))
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        app.send("POST", "/api/setup", None, Some(body(Some("s3cret-token"))))
            .await
            .status,
        StatusCode::OK
    );
}

#[tokio::test]
async fn concurrent_setup_creates_exactly_one_admin() {
    let app = TestApp::new().await;
    let mut handles = Vec::new();
    for i in 0..4 {
        let router = app.router.clone();
        handles.push(tokio::spawn(async move {
            use tower::ServiceExt;
            let req = axum::http::Request::builder()
                .method("POST")
                .uri("/api/setup")
                .header("host", "localhost")
                .header("content-type", "application/json")
                .body(Body::from(json!({ "username": format!("admin{i}"), "display_name": "x", "password": PASSWORD }).to_string()))
                .unwrap();
            router.oneshot(req).await.unwrap().status()
        }));
    }
    let mut ok = 0;
    for h in handles {
        if h.await.unwrap() == StatusCode::OK {
            ok += 1;
        }
    }
    assert_eq!(ok, 1);
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users")
        .fetch_one(&app.state.pool)
        .await
        .unwrap();
    assert_eq!(n, 1);
}

#[tokio::test]
async fn login_logout_me_and_cookie_flags() {
    let app = TestApp::new().await;
    app.setup_admin().await;
    let r = app.login("ADMIN", PASSWORD).await; // case-insensitive username
    assert_eq!(r.status, StatusCode::OK);
    let cookie = r
        .headers
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    assert!(cookie.starts_with("gk_session="));
    for flag in ["HttpOnly", "SameSite=Lax", "Path=/", "Max-Age=2592000"] {
        assert!(cookie.contains(flag), "{cookie}");
    }
    assert!(
        !cookie.contains("Secure"),
        "tests run with COOKIE_SECURE=false"
    );
    let s = TestApp::session_from(&r);
    let me = app.get("/api/auth/me", &s).await;
    assert_eq!(me.status, StatusCode::OK);
    assert_eq!(me.json()["user"]["username"], "admin");
    assert_eq!(me.json()["csrf_token"], s.csrf);

    // only the SHA-256 of the token is stored
    let token = s.cookie.trim_start_matches("gk_session=");
    let stored: Vec<String> = sqlx::query_scalar("SELECT token_hash FROM sessions")
        .fetch_all(&app.state.pool)
        .await
        .unwrap();
    assert!(!stored.iter().any(|h| h == token));
    assert!(stored.contains(&giftkeeper::util::sha256_hex(token)));

    let out = app.post("/api/auth/logout", &s, json!({})).await;
    assert_eq!(out.status, StatusCode::NO_CONTENT);
    assert!(
        out.headers
            .get(header::SET_COOKIE)
            .unwrap()
            .to_str()
            .unwrap()
            .contains("Max-Age=0")
    );
    assert_eq!(
        app.get("/api/auth/me", &s).await.status,
        StatusCode::UNAUTHORIZED
    );

    // wrong credentials: same answer for unknown user and wrong password
    let a = app.login("admin", "wrong-password-x").await;
    let b = app.login("nobody", "wrong-password-x").await;
    assert_eq!(
        (a.status, b.status),
        (StatusCode::UNAUTHORIZED, StatusCode::UNAUTHORIZED)
    );
    assert_eq!(a.json(), b.json());
}

#[tokio::test]
async fn secure_cookie_when_configured() {
    let app = TestApp::with_config(|c| c.cookie_secure = true).await;
    let r = app
        .send(
            "POST",
            "/api/setup",
            None,
            Some(json!({ "username": "admin", "display_name": "x", "password": PASSWORD })),
        )
        .await;
    assert!(
        r.headers
            .get(header::SET_COOKIE)
            .unwrap()
            .to_str()
            .unwrap()
            .contains("; Secure")
    );
}

#[tokio::test]
async fn csrf_and_origin_checks() {
    let app = TestApp::new().await;
    let s = app.setup_admin().await;
    // no token
    let r = app
        .raw(
            Method::POST,
            "/api/groups",
            &[
                ("cookie", s.cookie.clone()),
                ("content-type", "application/json".into()),
            ],
            Body::from(r#"{"name":"G"}"#),
        )
        .await;
    assert_eq!(
        (r.status, r.json()["error"].as_str().unwrap()),
        (StatusCode::FORBIDDEN, "csrf")
    );
    // wrong token
    let r = app
        .raw(
            Method::POST,
            "/api/groups",
            &[
                ("cookie", s.cookie.clone()),
                ("x-csrf-token", "nope".into()),
                ("content-type", "application/json".into()),
            ],
            Body::from(r#"{"name":"G"}"#),
        )
        .await;
    assert_eq!(r.json()["error"], "csrf");
    // matching origin OK
    let hdrs = |origin: &str| {
        vec![
            ("cookie", s.cookie.clone()),
            ("x-csrf-token", s.csrf.clone()),
            ("origin", origin.to_string()),
            ("content-type", "application/json".into()),
        ]
    };
    let r = app
        .raw(
            Method::POST,
            "/api/groups",
            &hdrs("http://localhost"),
            Body::from(r#"{"name":"G"}"#),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED);
    // foreign origin rejected even with a valid token
    let r = app
        .raw(
            Method::POST,
            "/api/groups",
            &hdrs("https://evil.example"),
            Body::from(r#"{"name":"G2"}"#),
        )
        .await;
    assert_eq!(
        (r.status, r.json()["error"].as_str().unwrap()),
        (StatusCode::FORBIDDEN, "csrf")
    );
    // origin check also covers login (no token needed there)
    let r = app
        .raw(
            Method::POST,
            "/api/auth/login",
            &[
                ("origin", "https://evil.example".into()),
                ("content-type", "application/json".into()),
            ],
            Body::from(json!({ "username": "admin", "password": PASSWORD }).to_string()),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    // GET needs no token
    assert_eq!(
        app.send(
            "GET",
            "/api/groups",
            Some(&Session {
                csrf: String::new(),
                ..s.clone()
            }),
            None
        )
        .await
        .status,
        StatusCode::OK
    );
}

#[tokio::test]
async fn public_url_origin() {
    let app =
        TestApp::with_config(|c| c.public_url = Some("https://gifts.example.org".into())).await;
    let s = app.setup_admin().await;
    let hdrs = |origin: &str| {
        vec![
            ("cookie", s.cookie.clone()),
            ("x-csrf-token", s.csrf.clone()),
            ("origin", origin.to_string()),
            ("content-type", "application/json".into()),
        ]
    };
    let ok = app
        .raw(
            Method::POST,
            "/api/groups",
            &hdrs("https://gifts.example.org"),
            Body::from(r#"{"name":"G"}"#),
        )
        .await;
    assert_eq!(ok.status, StatusCode::CREATED);
    let bad = app
        .raw(
            Method::POST,
            "/api/groups",
            &hdrs("https://other.example.org"),
            Body::from(r#"{"name":"G"}"#),
        )
        .await;
    assert_eq!(bad.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn login_rate_limiting() {
    let app = TestApp::with_config(|c| c.trust_proxy = true).await;
    app.setup_admin().await;
    let attempt = |ip: &'static str, user: &'static str, pw: &'static str| {
        let app = &app;
        async move {
            app.raw(
                Method::POST,
                "/api/auth/login",
                &[
                    ("x-forwarded-for", format!("10.9.9.9, {ip}")),
                    ("content-type", "application/json".into()),
                ],
                Body::from(json!({ "username": user, "password": pw }).to_string()),
            )
            .await
        }
    };
    for _ in 0..5 {
        assert_eq!(
            attempt("1.2.3.4", "admin", "bad-password-1").await.status,
            StatusCode::UNAUTHORIZED
        );
    }
    let r = attempt("1.2.3.4", "admin", PASSWORD).await;
    assert_eq!(
        r.status,
        StatusCode::TOO_MANY_REQUESTS,
        "even the right password is refused while locked"
    );
    assert_eq!(r.json()["error"], "rate_limited");
    let retry: u64 = r
        .headers
        .get(header::RETRY_AFTER)
        .unwrap()
        .to_str()
        .unwrap()
        .parse()
        .unwrap();
    assert!((1..=900).contains(&retry));
    // another IP is unaffected
    assert_eq!(
        attempt("5.6.7.8", "admin", PASSWORD).await.status,
        StatusCode::OK
    );
    // per-IP counter: failures against different names also lock the IP
    for i in 0..5 {
        let name: &'static str = Box::leak(format!("ghost{i}").into_boxed_str());
        assert_eq!(
            attempt("9.9.9.1", name, "bad-password-1").await.status,
            StatusCode::UNAUTHORIZED
        );
    }
    assert_eq!(
        attempt("9.9.9.1", "admin", PASSWORD).await.status,
        StatusCode::TOO_MANY_REQUESTS
    );
    // the spoofable left-most XFF entry is ignored (right-most is used)
    assert_eq!(
        attempt("1.2.3.4", "admin", PASSWORD).await.status,
        StatusCode::TOO_MANY_REQUESTS
    );
}

#[tokio::test]
async fn user_management_and_last_admin_protection() {
    let app = TestApp::new().await;
    let admin = app.setup_admin().await;
    let member = app.make_user(&admin, "anna", "member", None).await;

    // members cannot manage users; everyone can list the public view
    assert_eq!(app.post("/api/users", &member, json!({ "username": "x1x", "display_name": "x", "password": PASSWORD, "role": "member" })).await.status, StatusCode::FORBIDDEN);
    let list = app.get("/api/users", &member).await.json();
    assert_eq!(list.as_array().unwrap().len(), 2);
    assert!(list[0].get("password_hash").is_none() && list[0].get("created_at").is_none());

    // duplicate username (case-insensitive)
    let dup = app.post("/api/users", &admin, json!({ "username": "ANNA", "display_name": "x", "password": PASSWORD, "role": "member" })).await;
    assert_eq!(dup.status, StatusCode::CONFLICT);

    // last admin cannot be demoted, disabled or deleted
    let admin_id = admin.id();
    for body in [json!({ "role": "member" }), json!({ "disabled": true })] {
        let r = app
            .patch(&format!("/api/users/{admin_id}"), &admin, body)
            .await;
        assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.text());
    }
    // (deleting yourself is refused outright)
    assert_eq!(
        app.delete(&format!("/api/users/{admin_id}"), &admin)
            .await
            .status,
        StatusCode::CONFLICT
    );
    // with a second admin the first one can be demoted, the (now) last one not
    let admin2 = app.make_user(&admin, "boss", "admin", None).await;
    assert_eq!(
        app.patch(
            &format!("/api/users/{admin_id}"),
            &admin2,
            json!({ "role": "member" })
        )
        .await
        .status,
        StatusCode::OK
    );
    let admin2_id = admin2.id();
    assert_eq!(
        app.patch(
            &format!("/api/users/{admin2_id}"),
            &admin2,
            json!({ "role": "member" })
        )
        .await
        .status,
        StatusCode::CONFLICT
    );
    // a disabled admin does not count as active: re-enable and check delete protection
    assert_eq!(
        app.patch(
            &format!("/api/users/{admin_id}"),
            &admin2,
            json!({ "role": "admin", "disabled": true })
        )
        .await
        .status,
        StatusCode::OK
    );
    let other = app.make_user(&admin2, "carol", "admin", None).await;
    assert_eq!(
        app.delete(&format!("/api/users/{admin2_id}"), &other)
            .await
            .status,
        StatusCode::NO_CONTENT
    );
    let carol_id = other.id();
    let r = app
        .patch(
            &format!("/api/users/{carol_id}"),
            &other,
            json!({ "disabled": true }),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
}

#[tokio::test]
async fn disabled_user_cannot_login_and_sessions_die() {
    let app = TestApp::new().await;
    let admin = app.setup_admin().await;
    let anna = app.make_user(&admin, "anna", "member", None).await;
    let id = anna.id();
    app.ok(
        "PATCH",
        &format!("/api/users/{id}"),
        &admin,
        Some(json!({ "disabled": true })),
        200,
    )
    .await;
    assert_eq!(
        app.get("/api/auth/me", &anna).await.status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        app.login("anna", PASSWORD).await.status,
        StatusCode::UNAUTHORIZED
    );
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sessions WHERE user_id = ?1")
        .bind(&id)
        .fetch_one(&app.state.pool)
        .await
        .unwrap();
    assert_eq!(n, 0);
    app.ok(
        "PATCH",
        &format!("/api/users/{id}"),
        &admin,
        Some(json!({ "disabled": false })),
        200,
    )
    .await;
    assert_eq!(app.login("anna", PASSWORD).await.status, StatusCode::OK);
}

#[tokio::test]
async fn password_change_invalidates_other_sessions_and_profile_patch() {
    let app = TestApp::new().await;
    let admin = app.setup_admin().await;
    let second = app.login_ok("admin").await;
    let bad = app.post("/api/auth/password", &admin, json!({ "current_password": "wrong-wrong-wrong", "new_password": "a-brand-new-password" })).await;
    assert_eq!(bad.status, StatusCode::UNPROCESSABLE_ENTITY);
    let short = app
        .post(
            "/api/auth/password",
            &admin,
            json!({ "current_password": PASSWORD, "new_password": "short" }),
        )
        .await;
    assert_eq!(short.status, StatusCode::UNPROCESSABLE_ENTITY);
    let r = app
        .post(
            "/api/auth/password",
            &admin,
            json!({ "current_password": PASSWORD, "new_password": "a-brand-new-password" }),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    assert_eq!(
        app.get("/api/auth/me", &admin).await.status,
        StatusCode::OK,
        "current session survives"
    );
    assert_eq!(
        app.get("/api/auth/me", &second).await.status,
        StatusCode::UNAUTHORIZED,
        "other sessions are invalidated"
    );
    assert_eq!(
        app.login("admin", PASSWORD).await.status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        app.login("admin", "a-brand-new-password").await.status,
        StatusCode::OK
    );

    let p = app
        .ok(
            "PATCH",
            "/api/me",
            &admin,
            Some(json!({ "display_name": "  Jan  ", "locale": "en" })),
            200,
        )
        .await;
    assert_eq!(
        (
            p["display_name"].as_str().unwrap(),
            p["locale"].as_str().unwrap()
        ),
        ("Jan", "en")
    );
    assert_eq!(
        app.patch("/api/me", &admin, json!({ "role": "admin" }))
            .await
            .status,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        app.patch("/api/me", &admin, json!({ "locale": "de" }))
            .await
            .status,
        StatusCode::UNPROCESSABLE_ENTITY
    );
}

#[tokio::test]
async fn admin_password_reset_and_unauthenticated_access() {
    let app = TestApp::new().await;
    let admin = app.setup_admin().await;
    let anna = app.make_user(&admin, "anna", "member", None).await;
    let id = anna.id();
    app.ok(
        "PATCH",
        &format!("/api/users/{id}"),
        &admin,
        Some(json!({ "password": "reset-by-admin-123" })),
        200,
    )
    .await;
    assert_eq!(
        app.get("/api/auth/me", &anna).await.status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        app.login("anna", "reset-by-admin-123").await.status,
        StatusCode::OK
    );
    for uri in [
        "/api/groups",
        "/api/gifts",
        "/api/dashboard",
        "/api/sync/pull",
        "/api/users",
        "/api/photos/00000000-0000-4000-8000-000000000001",
    ] {
        let r = app.send("GET", uri, None, None).await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{uri}");
        assert_eq!(r.json()["error"], "unauthenticated");
    }
}

#[tokio::test]
async fn session_expiry_and_purge() {
    let app = TestApp::new().await;
    let admin = app.setup_admin().await;
    sqlx::query("UPDATE sessions SET expires_at = '2000-01-01T00:00:00.000Z'")
        .execute(&app.state.pool)
        .await
        .unwrap();
    assert_eq!(
        app.get("/api/auth/me", &admin).await.status,
        StatusCode::UNAUTHORIZED
    );
    // sync_ops older than 30 days are purged together with expired sessions
    let uid = {
        let fresh = app.login_ok("admin").await;
        fresh.id()
    };
    sqlx::query("INSERT INTO sync_ops (op_id, user_id, created_at, response) VALUES ('old', ?1, '2000-01-01T00:00:00.000Z', '{}'), ('new', ?1, ?2, '{}')")
        .bind(&uid)
        .bind(giftkeeper::util::now_ts())
        .execute(&app.state.pool)
        .await
        .unwrap();
    giftkeeper::auth::purge_expired(&app.state).await.unwrap();
    let ops: Vec<String> = sqlx::query_scalar("SELECT op_id FROM sync_ops")
        .fetch_all(&app.state.pool)
        .await
        .unwrap();
    assert_eq!(ops, vec!["new".to_string()]);
    let sessions: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sessions")
        .fetch_one(&app.state.pool)
        .await
        .unwrap();
    assert_eq!(sessions, 1);
}

#[tokio::test]
async fn data_survives_restart() {
    let app = TestApp::new().await;
    let admin = app.setup_admin().await;
    let pid = app.make_person(&admin, "Eva").await;
    app.make_gift(
        &admin,
        json!({ "title": "Book", "recipients": [{ "person_id": pid }] }),
    )
    .await;
    let app = app.restart().await;
    let admin = app.login_ok("admin").await;
    assert_eq!(
        app.get("/api/people", &admin)
            .await
            .json()
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        app.get("/api/gifts", &admin)
            .await
            .json()
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        app.get("/api/sync/pull", &admin).await.json()["gift_ids"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[tokio::test]
async fn json_errors_and_404_and_headers() {
    let app = TestApp::new().await;
    let admin = app.setup_admin().await;
    let r = app.send("GET", "/api/nope", Some(&admin), None).await;
    assert_eq!(
        (r.status, r.json()["error"].as_str().unwrap()),
        (StatusCode::NOT_FOUND, "not_found")
    );
    let r = app
        .raw(
            Method::POST,
            "/api/groups",
            &[
                ("cookie", admin.cookie.clone()),
                ("x-csrf-token", admin.csrf.clone()),
                ("content-type", "application/json".into()),
            ],
            Body::from("{not json"),
        )
        .await;
    assert_eq!(
        (r.status, r.json()["error"].as_str().unwrap()),
        (StatusCode::BAD_REQUEST, "bad_request")
    );
    let big = "x".repeat(2 * 1024 * 1024);
    let r = app
        .post("/api/groups", &admin, json!({ "name": big }))
        .await;
    assert_eq!(
        (r.status, r.json()["error"].as_str().unwrap()),
        (StatusCode::PAYLOAD_TOO_LARGE, "too_large")
    );
    // security headers and no-store on API responses
    let r = app.send("GET", "/api/health", None, None).await;
    assert_eq!(r.headers.get("cache-control").unwrap(), "no-store");
    assert_eq!(r.headers.get("x-content-type-options").unwrap(), "nosniff");
    assert_eq!(r.headers.get("x-frame-options").unwrap(), "DENY");
    assert_eq!(r.headers.get("referrer-policy").unwrap(), "same-origin");
    assert!(
        r.headers
            .get("content-security-policy")
            .unwrap()
            .to_str()
            .unwrap()
            .contains("default-src 'self'")
    );
    assert!(r.headers.get("permissions-policy").is_some());
}

#[tokio::test]
async fn static_files_and_spa_fallback() {
    let dir = tempfile::tempdir().unwrap();
    let static_dir = dir.path().join("static");
    std::fs::create_dir_all(static_dir.join("assets")).unwrap();
    std::fs::write(
        static_dir.join("index.html"),
        "<!doctype html><title>GK</title>",
    )
    .unwrap();
    std::fs::write(static_dir.join("assets/app-abc123.js"), "console.log(1)").unwrap();
    std::fs::write(static_dir.join("sw.js"), "// sw").unwrap();
    std::fs::write(static_dir.join("manifest.webmanifest"), "{}").unwrap();
    let config = giftkeeper::Config::for_tests(dir.path());
    let app = TestApp::from_parts(dir, config).await;
    let r = app.send("GET", "/", None, None).await;
    assert_eq!(r.status, StatusCode::OK);
    assert!(r.text().contains("GK"));
    assert_eq!(r.headers.get("cache-control").unwrap(), "no-cache");
    let spa = app.send("GET", "/gifts/some-id", None, None).await;
    assert_eq!(
        (spa.status, spa.text().contains("GK")),
        (StatusCode::OK, true)
    );
    assert_eq!(spa.headers.get("cache-control").unwrap(), "no-cache");
    let asset = app.send("GET", "/assets/app-abc123.js", None, None).await;
    assert_eq!(
        asset.headers.get("cache-control").unwrap(),
        "public, max-age=31536000, immutable"
    );
    assert_eq!(
        app.send("GET", "/assets/missing.js", None, None)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    for f in ["/sw.js", "/manifest.webmanifest", "/index.html"] {
        let r = app.send("GET", f, None, None).await;
        assert_eq!(r.status, StatusCode::OK, "{f}");
        assert_eq!(r.headers.get("cache-control").unwrap(), "no-cache", "{f}");
        assert!(r.headers.get("x-frame-options").is_some());
    }
    // unknown API paths never fall back to index.html
    let r = app.send("GET", "/api/unknown", None, None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    assert_eq!(r.json()["error"], "not_found");
}
