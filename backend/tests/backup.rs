mod common;

use std::io::Read;
use std::path::Path;

use axum::http::StatusCode;
use common::*;
use giftkeeper::{Config, cli};
use serde_json::json;

fn archive_entries(path: &Path) -> Vec<String> {
    let f = std::fs::File::open(path).unwrap();
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(f));
    tar.entries()
        .unwrap()
        .map(|e| e.unwrap().path().unwrap().to_string_lossy().to_string())
        .collect()
}

fn config_of(app: &TestApp) -> Config {
    (*app.state.config).clone()
}

/// Writes a tar.gz with arbitrary `(name, bytes)` entries.
fn write_archive(path: &Path, entries: &[(&str, Vec<u8>)]) {
    let f = std::fs::File::create(path).unwrap();
    let mut b = tar::Builder::new(flate2::write::GzEncoder::new(
        f,
        flate2::Compression::fast(),
    ));
    for (name, data) in entries {
        let mut h = tar::Header::new_gnu();
        h.set_size(data.len() as u64);
        h.set_mode(0o600);
        // `set_path` rejects `..`; write the raw name like a hostile archive would.
        let raw = name.as_bytes();
        h.as_old_mut().name[..raw.len()].copy_from_slice(raw);
        h.set_cksum();
        b.append(&h, data.as_slice()).unwrap();
    }
    b.into_inner().unwrap().finish().unwrap();
}

async fn seed(app: &TestApp, admin: &Session) -> (String, String) {
    let eva = app.make_person(admin, "Eva").await;
    let photo = app
        .upload("/api/photos", admin, "a.png", &png(40, 30))
        .await
        .json()["id"]
        .as_str()
        .unwrap()
        .to_string();
    app.ok(
        "PATCH",
        &format!("/api/people/{eva}"),
        admin,
        Some(json!({ "photo_id": photo })),
        200,
    )
    .await;
    let g = app.make_gift(admin, json!({ "title": "Backed-up gift", "recipients": [{ "person_id": eva }], "estimated_price": 4200 })).await;
    (g["id"].as_str().unwrap().to_string(), photo)
}

#[tokio::test]
async fn cli_backup_restore_round_trip_restores_data_and_photos() {
    let app = TestApp::new().await;
    let admin = app.setup_admin().await;
    let (gift, photo) = seed(&app, &admin).await;
    let archive = app.dir.path().join("backups").join("b.tar.gz");
    cli::backup_to(&config_of(&app), &archive).await.unwrap();
    let entries = archive_entries(&archive);
    assert!(
        entries.contains(&"manifest.json".to_string())
            && entries.contains(&"giftkeeper.db".to_string())
    );
    assert!(
        entries.contains(&format!("photos/{photo}.jpg"))
            && entries.contains(&format!("photos/{photo}.thumb.jpg"))
    );
    assert!(
        entries
            .iter()
            .all(|e| e == "manifest.json" || e == "giftkeeper.db" || e.starts_with("photos/"))
    );
    // the snapshot is not left behind in DATA_DIR
    assert!(std::fs::read_dir(app.dir.path()).unwrap().all(|e| {
        !e.unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with("backup-snapshot")
    }));

    // damage the live data after the backup
    app.ok("DELETE", &format!("/api/gifts/{gift}"), &admin, None, 204)
        .await;
    app.make_person(&admin, "Added later").await;
    let newer = app
        .upload("/api/photos", &admin, "n.png", &png(10, 10))
        .await
        .json()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let config = config_of(&app);
    let dir_path = app.dir.path().to_path_buf();
    let TestApp { state, dir, router } = app;
    drop(router);
    state.pool.close().await;
    drop(state);

    cli::restore_from(&config, &archive).await.unwrap();
    // previous state is kept next to the new one
    let names: Vec<String> = std::fs::read_dir(&dir_path)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    assert!(
        names
            .iter()
            .any(|n| n.starts_with("giftkeeper.db.pre-restore-")),
        "{names:?}"
    );
    assert!(
        names.iter().any(|n| n.starts_with("photos.pre-restore-")),
        "{names:?}"
    );

    let app = TestApp::from_parts(dir, config).await;
    let admin = app.login_ok("admin").await;
    assert_eq!(
        app.get("/api/people", &admin)
            .await
            .json()
            .as_array()
            .unwrap()
            .len(),
        1,
        "post-backup person is gone"
    );
    let g = app.get(&format!("/api/gifts/{gift}"), &admin).await;
    assert_eq!(g.status, StatusCode::OK);
    assert_eq!(g.json()["estimated_price"], 4200);
    assert_eq!(
        app.get(&format!("/api/photos/{photo}"), &admin)
            .await
            .status,
        StatusCode::OK,
        "photo files restored"
    );
    assert!(
        !app.dir
            .path()
            .join("photos")
            .join(format!("{newer}.jpg"))
            .exists(),
        "photos not in the backup are not part of the restored state"
    );
}

#[tokio::test]
async fn admin_backup_download_and_staged_restore_on_restart() {
    let app = TestApp::new().await;
    let admin = app.setup_admin().await;
    let member = app.make_user(&admin, "anna", "member", None).await;
    let (gift, photo) = seed(&app, &admin).await;
    assert_eq!(
        app.get("/api/admin/backup", &member).await.status,
        StatusCode::FORBIDDEN
    );
    let r = app.get("/api/admin/backup", &admin).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.headers.get("content-type").unwrap(), "application/gzip");
    assert!(
        r.headers
            .get("content-disposition")
            .unwrap()
            .to_str()
            .unwrap()
            .contains("attachment")
    );
    let backup_bytes = r.bytes.clone();
    // no download temp file left in the data dir
    assert!(std::fs::read_dir(app.dir.path()).unwrap().all(|e| {
        !e.unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with("backup-download")
    }));
    let tmp = app.dir.path().join("downloaded.tar.gz");
    std::fs::write(&tmp, &backup_bytes).unwrap();
    assert!(archive_entries(&tmp).contains(&"giftkeeper.db".to_string()));

    app.ok("DELETE", &format!("/api/gifts/{gift}"), &admin, None, 204)
        .await;

    // members cannot restore; invalid archives are refused and nothing is staged
    let (ct, body) = multipart_file("file", "b.tar.gz", &backup_bytes);
    let post = |s: &Session, ct: String, body: Vec<u8>| {
        let app = &app;
        let h = vec![
            ("cookie", s.cookie.clone()),
            ("x-csrf-token", s.csrf.clone()),
            ("content-type", ct),
        ];
        async move {
            app.raw(
                axum::http::Method::POST,
                "/api/admin/restore",
                &h,
                axum::body::Body::from(body),
            )
            .await
        }
    };
    assert_eq!(
        post(&member, ct.clone(), body.clone()).await.status,
        StatusCode::FORBIDDEN
    );
    let (ct2, junk) = multipart_file("file", "b.tar.gz", b"this is not a tar.gz");
    assert_eq!(
        post(&admin, ct2, junk).await.status,
        StatusCode::BAD_REQUEST
    );
    let pending = app.dir.path().join("restore").join("pending.tar.gz");
    assert!(!pending.exists());
    let leftovers: Vec<_> = std::fs::read_dir(app.dir.path().join("restore"))
        .unwrap()
        .collect();
    assert!(
        leftovers.is_empty(),
        "failed uploads are cleaned up: {leftovers:?}"
    );

    let r = post(&admin, ct, body).await;
    assert_eq!(
        (r.status, r.json()),
        (StatusCode::ACCEPTED, json!({ "staged": true }))
    );
    assert!(pending.exists());
    // live data is untouched until restart
    assert_eq!(
        app.get(&format!("/api/gifts/{gift}"), &admin).await.status,
        StatusCode::NOT_FOUND
    );

    let app = app.restart().await;
    assert!(
        !app.dir
            .path()
            .join("restore")
            .join("pending.tar.gz")
            .exists(),
        "staged file consumed"
    );
    let admin = app.login_ok("admin").await;
    assert_eq!(
        app.get(&format!("/api/gifts/{gift}"), &admin).await.status,
        StatusCode::OK
    );
    assert_eq!(
        app.get(&format!("/api/photos/{photo}"), &admin)
            .await
            .status,
        StatusCode::OK
    );
    let names: Vec<String> = std::fs::read_dir(app.dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    assert!(
        names
            .iter()
            .any(|n| n.starts_with("giftkeeper.db.pre-restore-"))
    );
}

#[tokio::test]
async fn restore_rejects_hostile_or_incompatible_archives() {
    let app = TestApp::new().await;
    let admin = app.setup_admin().await;
    seed(&app, &admin).await;
    let good = app.dir.path().join("good.tar.gz");
    cli::backup_to(&config_of(&app), &good).await.unwrap();
    // unpack the good one to reuse its parts
    let mut parts: std::collections::BTreeMap<String, Vec<u8>> = Default::default();
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(
        std::fs::File::open(&good).unwrap(),
    ));
    for e in tar.entries().unwrap() {
        let mut e = e.unwrap();
        let name = e.path().unwrap().to_string_lossy().to_string();
        let mut buf = Vec::new();
        e.read_to_end(&mut buf).unwrap();
        parts.insert(name, buf);
    }
    let db = parts["giftkeeper.db"].clone();
    let manifest = parts["manifest.json"].clone();
    let config = config_of(&app);
    let try_restore = |entries: Vec<(&'static str, Vec<u8>)>| {
        let config = config.clone();
        let path = app.dir.path().join("x.tar.gz");
        async move {
            write_archive(&path, &entries);
            giftkeeper::backup::validate_archive(&config, &path).await
        }
    };
    assert!(
        try_restore(vec![
            ("manifest.json", manifest.clone()),
            ("giftkeeper.db", db.clone())
        ])
        .await
        .is_ok()
    );
    assert!(
        try_restore(vec![("giftkeeper.db", db.clone())])
            .await
            .unwrap_err()
            .contains("manifest")
    );
    assert!(
        try_restore(vec![("manifest.json", manifest.clone())])
            .await
            .unwrap_err()
            .contains("giftkeeper.db")
    );
    assert!(
        try_restore(vec![
            (
                "manifest.json",
                br#"{"format":"other","version":1}"#.to_vec()
            ),
            ("giftkeeper.db", db.clone())
        ])
        .await
        .unwrap_err()
        .contains("format")
    );
    assert!(
        try_restore(vec![
            ("manifest.json", manifest.clone()),
            ("giftkeeper.db", db.clone()),
            ("../evil.txt", b"x".to_vec())
        ])
        .await
        .unwrap_err()
        .contains("unexpected")
    );
    assert!(
        try_restore(vec![
            ("manifest.json", manifest.clone()),
            ("giftkeeper.db", db.clone()),
            ("photos/../../etc/passwd", b"x".to_vec())
        ])
        .await
        .unwrap_err()
        .contains("unexpected")
    );
    assert!(
        try_restore(vec![
            ("manifest.json", manifest.clone()),
            ("giftkeeper.db", db.clone()),
            ("photos/not-a-uuid.jpg", b"x".to_vec())
        ])
        .await
        .unwrap_err()
        .contains("unexpected")
    );
    // corrupted database file
    let mut corrupt = db.clone();
    for b in corrupt.iter_mut().skip(4096).take(8192) {
        *b ^= 0xFF;
    }
    assert!(
        try_restore(vec![
            ("manifest.json", manifest.clone()),
            ("giftkeeper.db", corrupt)
        ])
        .await
        .is_err()
    );
    assert!(
        try_restore(vec![
            ("manifest.json", manifest.clone()),
            ("giftkeeper.db", b"not a database".to_vec())
        ])
        .await
        .is_err()
    );

    // database from a newer GiftKeeper (unknown migration) is refused
    let newer_path = app.dir.path().join("newer.db");
    std::fs::write(&newer_path, &db).unwrap();
    {
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(giftkeeper::db::connect_options(&newer_path, false))
            .await
            .unwrap();
        sqlx::query("INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time) VALUES (9999, 'future', 1, X'00', 0)").execute(&pool).await.unwrap();
        sqlx::query("PRAGMA wal_checkpoint(TRUNCATE)")
            .execute(&pool)
            .await
            .unwrap();
        pool.close().await;
    }
    let newer = std::fs::read(&newer_path).unwrap();
    let err = try_restore(vec![
        ("manifest.json", manifest.clone()),
        ("giftkeeper.db", newer),
    ])
    .await
    .unwrap_err();
    assert!(err.contains("newer"), "{err}");
    // a failed restore leaves the live data alone
    assert!(config.db_path().exists());
    assert_eq!(
        app.get("/api/people", &admin)
            .await
            .json()
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[tokio::test]
async fn healthcheck_and_set_password_cli() {
    let app = TestApp::new().await;
    let admin = app.setup_admin().await;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let router = app.router.clone();
    let server = tokio::spawn(async move {
        axum::serve(
            listener,
            router.into_make_service_with_connect_info::<std::net::SocketAddr>(),
        )
        .await
        .unwrap()
    });
    let mut config = config_of(&app);
    config.bind = format!("0.0.0.0:{port}");
    cli::healthcheck(&config).await.unwrap();
    server.abort();
    let _ = server.await;
    assert!(
        cli::healthcheck(&config).await.is_err(),
        "nothing listening any more"
    );

    // set-password: recovery path, ends sessions, validates length
    assert!(cli::set_password(&config, "admin", "short").await.is_err());
    assert!(
        cli::set_password(&config, "ghost", "a-long-enough-password")
            .await
            .unwrap_err()
            .contains("not found")
    );
    cli::set_password(&config, "admin", "a-new-recovery-password\n")
        .await
        .unwrap();
    assert_eq!(
        app.get("/api/auth/me", &admin).await.status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        app.login("admin", PASSWORD).await.status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        app.login("admin", "a-new-recovery-password").await.status,
        StatusCode::OK
    );
}
