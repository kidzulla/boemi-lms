//! `POST /uploads/images` (FR-14, `docs/TRD.md` 6.9) and the signed
//! `GET /images/{key}` (`docs/TRD.md` 7).

use std::io::Cursor;

use axum::http::{Method, StatusCode, header};
use boemi_domain::auth::Role;
use boemi_test_support::{TestApp, TestRequest, assert_role_matrix, teacher_with_assignment};
use image::{DynamicImage, ImageBuffer, ImageFormat, Rgba};
use serde_json::json;

fn png(w: u32, h: u32) -> Vec<u8> {
    let img = ImageBuffer::from_fn(w, h, |x, y| {
        Rgba([(x % 256) as u8, (y % 256) as u8, 90, 255])
    });
    let mut out = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(img)
        .write_to(&mut out, ImageFormat::Png)
        .unwrap();
    out.into_inner()
}

#[tokio::test]
async fn only_teachers_can_upload() {
    let app = TestApp::spawn().await;
    assert_role_matrix(
        &app,
        app.router(),
        Method::POST,
        "/api/v1/uploads/images",
        None,
        &[Role::Teacher],
    )
    .await;
}

#[tokio::test]
async fn upload_compresses_records_and_signs_urls() {
    let app = TestApp::spawn().await;
    let t = teacher_with_assignment(&app, "guru.u").await;

    let res = app
        .send(
            TestRequest::post("/api/v1/uploads/images")
                .session(&t.cookie)
                .multipart_file("file", "foto.png", "image/png", &png(2000, 1500)),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    let body = res.json.clone().unwrap();
    let key = body["image_key"].as_str().unwrap();
    assert!(
        key.starts_with("questions/") && key.ends_with("/full.webp"),
        "{key}"
    );
    assert_eq!(body["width"], 1600);
    assert_eq!(body["height"], 1200);
    assert!(body["bytes"].as_u64().unwrap() > 0);
    let url = body["url"].as_str().unwrap();
    let thumb_url = body["thumb_url"].as_str().unwrap();
    assert!(
        url.starts_with(&format!("/api/v1/images/{key}?exp=")),
        "{url}"
    );
    assert!(thumb_url.contains("/thumb.webp?exp="), "{thumb_url}");

    // Recorded in `images` and the audit log.
    let (kind, w): (String, i32) = sqlx::query_as("SELECT kind, width FROM images WHERE key = $1")
        .bind(key)
        .fetch_one(app.pool())
        .await
        .unwrap();
    assert_eq!((kind.as_str(), w), ("question", 1600));
    let n: i64 =
        sqlx::query_scalar("SELECT count(*) FROM audit_logs WHERE action = 'image.uploaded'")
            .fetch_one(app.pool())
            .await
            .unwrap();
    assert_eq!(n, 1);

    // Signed URLs serve WebP without a session.
    let res = app.send(TestRequest::get(url)).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.headers[header::CONTENT_TYPE], "image/webp");
    assert_eq!(res.headers[header::CACHE_CONTROL], "private, max-age=900");
    let decoded = image::load_from_memory(&res.bytes).unwrap();
    assert_eq!((decoded.width(), decoded.height()), (1600, 1200));
    let res = app.send(TestRequest::get(thumb_url)).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(image::load_from_memory(&res.bytes).unwrap().width(), 400);

    // Same picture again → same key (content hash), still 201.
    let res = app
        .send(
            TestRequest::post("/api/v1/uploads/images")
                .session(&t.cookie)
                .multipart_file("file", "foto.png", "image/png", &png(2000, 1500)),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED);
    assert_eq!(res.json.unwrap()["image_key"], key);

    // The key can now be used on a question and the option.
    let res = app
        .send(
            TestRequest::post("/api/v1/teacher/rooms")
                .session(&t.cookie)
                .json(json!({ "title": "UH", "subject_id": t.subject_id, "duration_minutes": 30 })),
        )
        .await;
    let room_id = res.str("id").to_owned();
    let res = app
        .send(
            TestRequest::post(&format!("/api/v1/teacher/rooms/{room_id}/questions"))
                .session(&t.cookie)
                .json(json!({
                    "body": "Perhatikan gambar.",
                    "image_key": key,
                    "options": [
                        { "image_key": key, "is_correct": true },
                        { "body": "Bukan" },
                    ]
                })),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    let q = res.json.unwrap();
    assert!(q["image_url"].as_str().unwrap().contains("/full.webp?exp="));
    assert!(
        q["thumb_url"]
            .as_str()
            .unwrap()
            .contains("/thumb.webp?exp=")
    );
    assert_eq!(q["options"][0]["body"], serde_json::Value::Null);
    assert!(q["options"][0]["image_url"].as_str().is_some());
}

#[tokio::test]
async fn upload_rejects_bad_format_and_size() {
    let app = TestApp::spawn().await;
    let t = teacher_with_assignment(&app, "guru.x").await;
    let res = app
        .send(
            TestRequest::post("/api/v1/uploads/images")
                .session(&t.cookie)
                .multipart_file("file", "a.svg", "image/svg+xml", b"<svg xmlns='x'></svg>"),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        res.field_message("file"),
        Some("Format harus JPG, PNG, atau WebP")
    );

    let big = vec![0u8; 2 * 1024 * 1024 + 1];
    let res = app
        .send(
            TestRequest::post("/api/v1/uploads/images")
                .session(&t.cookie)
                .multipart_file("file", "big.png", "image/png", &big),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.field_message("file"), Some("Maksimal 2 MB"));

    let res = app
        .send(TestRequest::post("/api/v1/uploads/images").session(&t.cookie))
        .await;
    assert!(
        res.status == StatusCode::UNPROCESSABLE_ENTITY || res.status == StatusCode::BAD_REQUEST,
        "{:?}",
        res.status
    );
}

#[tokio::test]
async fn signed_image_rejects_tampering_expiry_and_foreign_prefixes() {
    let app = TestApp::spawn().await;
    let t = teacher_with_assignment(&app, "guru.s").await;
    let res = app
        .send(
            TestRequest::post("/api/v1/uploads/images")
                .session(&t.cookie)
                .multipart_file("file", "foto.png", "image/png", &png(100, 80)),
        )
        .await;
    let body = res.json.unwrap();
    let key = body["image_key"].as_str().unwrap().to_owned();
    let url = body["url"].as_str().unwrap().to_owned();
    let (path, query) = url.split_once('?').unwrap();
    let (exp, sig) = query.split_once('&').unwrap();
    let exp = exp.strip_prefix("exp=").unwrap();
    let sig = sig.strip_prefix("sig=").unwrap();

    // Wrong signature.
    let res = app
        .send(TestRequest::get(&format!("{path}?exp={exp}&sig=AAAA")))
        .await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
    assert_eq!(res.code(), Some("NOT_FOUND"));
    // Expiry moved.
    let later: i64 = exp.parse::<i64>().unwrap() + 60;
    let res = app
        .send(TestRequest::get(&format!("{path}?exp={later}&sig={sig}")))
        .await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
    // Expired: sign for the past with the real signer.
    let past = time::OffsetDateTime::now_utc() - time::Duration::hours(1);
    let signed = app.state().image_signer.sign(&key, past);
    let res = app
        .send(TestRequest::get(&format!(
            "{path}?exp={}&sig={}",
            signed.exp, signed.sig
        )))
        .await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
    // Missing query.
    let res = app.send(TestRequest::get(path)).await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST);
    // Branding keys are not served here even when correctly signed.
    let signed = app
        .state()
        .image_signer
        .sign("branding/abc/logo.webp", time::OffsetDateTime::now_utc());
    let res = app
        .send(TestRequest::get(&format!(
            "/api/v1/images/branding/abc/logo.webp?exp={}&sig={}",
            signed.exp, signed.sig
        )))
        .await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
    // Valid URL still works.
    let res = app.send(TestRequest::get(&url)).await;
    assert_eq!(res.status, StatusCode::OK);
}
