mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::json;

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

/// JPEG (w×h) with an APP1/EXIF segment carrying orientation and fake GPS text.
fn jpeg_with_exif(w: u32, h: u32, orientation: u16) -> Vec<u8> {
    let img = image::RgbImage::from_pixel(w, h, image::Rgb([20, 120, 220]));
    let mut plain = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut plain, 90)
        .encode_image(&img)
        .unwrap();
    assert_eq!(&plain[0..2], &[0xFF, 0xD8]);
    let mut tiff: Vec<u8> = vec![
        0x49, 0x49, 0x2A, 0x00, 0x08, 0x00, 0x00, 0x00, 0x01, 0x00, 0x12, 0x01, 0x03, 0x00, 0x01,
        0x00, 0x00, 0x00,
    ];
    tiff.extend_from_slice(&orientation.to_le_bytes());
    tiff.extend_from_slice(&[0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);
    tiff.extend_from_slice(b"GPSLatitude=50.0755N;SECRET-CAMERA-SERIAL");
    let mut payload = b"Exif\0\0".to_vec();
    payload.extend_from_slice(&tiff);
    let mut out = vec![0xFF, 0xD8, 0xFF, 0xE1];
    out.extend_from_slice(&((payload.len() + 2) as u16).to_be_bytes());
    out.extend_from_slice(&payload);
    out.extend_from_slice(&plain[2..]);
    out
}

#[tokio::test]
async fn upload_strips_metadata_applies_orientation_and_resizes() {
    let app = TestApp::new().await;
    let admin = app.setup_admin().await;
    let original = jpeg_with_exif(300, 100, 6);
    assert!(contains(&original, b"Exif") && contains(&original, b"GPSLatitude"));
    let r = app
        .upload("/api/photos", &admin, "holiday.JPG", &original)
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.text());
    let body = r.json();
    // orientation 6 = rotate 90° → 100 × 300 after applying it
    assert_eq!(
        (body["width"].as_u64(), body["height"].as_u64()),
        (Some(100), Some(300))
    );
    let id = body["id"].as_str().unwrap();

    for (uri, max_side) in [
        (format!("/api/photos/{id}"), 1600),
        (format!("/api/photos/{id}?size=full"), 1600),
        (format!("/api/photos/{id}?size=thumb"), 400),
    ] {
        let r = app.get(&uri, &admin).await;
        assert_eq!(r.status, StatusCode::OK);
        assert_eq!(r.headers.get("content-type").unwrap(), "image/jpeg");
        assert_eq!(
            r.headers.get("cache-control").unwrap(),
            "private, max-age=86400"
        );
        assert_eq!(r.headers.get("x-content-type-options").unwrap(), "nosniff");
        assert!(
            !contains(&r.bytes, b"Exif"),
            "{uri} still contains an Exif marker"
        );
        assert!(!contains(&r.bytes, b"GPS"), "{uri} still contains GPS data");
        assert!(!contains(&r.bytes, b"SECRET-CAMERA-SERIAL"));
        let img = image::load_from_memory(&r.bytes).unwrap();
        assert!(img.width() <= max_side && img.height() <= max_side);
    }
    // the stored files themselves are clean too, and live under DATA_DIR/photos
    for file in [format!("{id}.jpg"), format!("{id}.thumb.jpg")] {
        let bytes = std::fs::read(app.dir.path().join("photos").join(&file)).unwrap();
        assert!(
            !contains(&bytes, b"Exif") && !contains(&bytes, b"GPS"),
            "{file}"
        );
        assert!(
            !bytes.windows(2).any(|w| w == [0xFF, 0xE1]),
            "{file} has an APP1 segment"
        );
    }
    let thumb = image::load_from_memory(
        &app.get(&format!("/api/photos/{id}?size=thumb"), &admin)
            .await
            .bytes,
    )
    .unwrap();
    assert_eq!(
        (thumb.width(), thumb.height()),
        (100, 300),
        "small images are never upscaled"
    );

    // large images are scaled down to 1600 px / 400 px
    let r = app
        .upload("/api/photos", &admin, "big.png", &png(3000, 2000))
        .await;
    assert_eq!(r.status, StatusCode::CREATED);
    assert_eq!(
        (r.json()["width"].as_u64(), r.json()["height"].as_u64()),
        (Some(1600), Some(1067))
    );
    let tid = r.json()["id"].as_str().unwrap().to_string();
    let t = image::load_from_memory(
        &app.get(&format!("/api/photos/{tid}?size=thumb"), &admin)
            .await
            .bytes,
    )
    .unwrap();
    assert_eq!(t.width(), 400);
    // db row
    let (ct, size): (String, i64) =
        sqlx::query_as("SELECT content_type, byte_size FROM photos WHERE id = ?1")
            .bind(&tid)
            .fetch_one(&app.state.pool)
            .await
            .unwrap();
    assert_eq!(ct, "image/jpeg");
    assert!(size > 0);
}

#[tokio::test]
async fn upload_validation() {
    let app = TestApp::with_config(|c| c.max_upload_mb = 1).await;
    let admin = app.setup_admin().await;
    // type is decided by magic bytes, not by name
    let r = app
        .upload("/api/photos", &admin, "evil.jpg", b"GIF89a\x01\x00\x01\x00")
        .await;
    assert_eq!(
        (
            r.status,
            r.json()["fields"]["file"].as_str().unwrap().to_string()
        ),
        (StatusCode::UNPROCESSABLE_ENTITY, "invalid".to_string())
    );
    assert_eq!(
        app.upload(
            "/api/photos",
            &admin,
            "x.png",
            b"<svg xmlns='http://www.w3.org/2000/svg'><script>alert(1)</script></svg>"
        )
        .await
        .status,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        app.upload("/api/photos", &admin, "x.png", b"%PDF-1.7")
            .await
            .status,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    // truncated image with valid magic bytes
    let mut broken = png(50, 50);
    broken.truncate(60);
    assert_eq!(
        app.upload("/api/photos", &admin, "x.png", &broken)
            .await
            .status,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    // a PNG named .jpg is fine
    assert_eq!(
        app.upload("/api/photos", &admin, "really-a-png.jpg", &png(10, 10))
            .await
            .status,
        StatusCode::CREATED
    );
    // > 40 megapixels
    let r = app
        .upload("/api/photos", &admin, "huge.png", &png(10_000, 5_000))
        .await;
    assert_eq!(
        (
            r.status,
            r.json()["fields"]["file"].as_str().unwrap().to_string()
        ),
        (StatusCode::UNPROCESSABLE_ENTITY, "out_of_range".to_string())
    );
    // size limit
    let mut big = png(20, 20);
    big.extend(std::iter::repeat_n(0u8, 1_300_000));
    let r = app.upload("/api/photos", &admin, "big.png", &big).await;
    assert_eq!(
        (r.status, r.json()["error"].as_str().unwrap().to_string()),
        (StatusCode::PAYLOAD_TOO_LARGE, "too_large".to_string())
    );
    // missing field
    let (ct, body) = multipart_file("other", "a.png", &png(5, 5));
    let r = app
        .raw(
            axum::http::Method::POST,
            "/api/photos",
            &[
                ("cookie", admin.cookie.clone()),
                ("x-csrf-token", admin.csrf.clone()),
                ("content-type", ct),
            ],
            axum::body::Body::from(body),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    // auth + csrf required; bad ids; unknown size
    assert_eq!(
        app.raw(
            axum::http::Method::POST,
            "/api/photos",
            &[],
            axum::body::Body::empty()
        )
        .await
        .status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        app.get("/api/photos/not-an-id", &admin).await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        app.get(
            &format!("/api/photos/{}", giftkeeper::util::new_id()),
            &admin
        )
        .await
        .status,
        StatusCode::NOT_FOUND
    );
    let ok = app
        .upload("/api/photos", &admin, "a.png", &png(10, 10))
        .await
        .json();
    let id = ok["id"].as_str().unwrap();
    assert_eq!(
        app.get(&format!("/api/photos/{id}?size=huge"), &admin)
            .await
            .status,
        StatusCode::BAD_REQUEST
    );
    // no stray temp files
    let leftovers: Vec<String> = std::fs::read_dir(app.dir.path().join("photos"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
        .filter(|n| n.ends_with(".tmp"))
        .collect();
    assert!(leftovers.is_empty());
    // photo ids can be attached to people and gifts, garbage ids cannot
    let p = app
        .ok(
            "POST",
            "/api/people",
            &admin,
            Some(json!({ "name": "Eva", "photo_id": id })),
            201,
        )
        .await;
    assert_eq!(p["photo_id"], id);
}
