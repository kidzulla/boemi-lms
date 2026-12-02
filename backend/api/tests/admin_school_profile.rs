//! `/admin/school-profile` (ADR-10, FR-49): text + colour contrast, logo
//! and login background through the compression pipeline, public branding
//! with ETag, and `/public/images/{key}`.

use std::io::Cursor;

use axum::http::{Method, StatusCode, header};
use boemi_domain::auth::Role;
use boemi_test_support::{DEFAULT_PASSWORD, TestApp, TestRequest, assert_role_matrix};
use image::{DynamicImage, ImageBuffer, ImageFormat, Rgba};
use serde_json::json;

async fn admin(app: &TestApp) -> String {
    app.complete_setup().await;
    app.login("admin", DEFAULT_PASSWORD).await
}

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

fn profile_body(color: &str) -> serde_json::Value {
    json!({
        "name": "SMP Harapan Bangsa", "npsn": "20212345", "address": "Jl. Raya 12",
        "phone": "0263 321456", "email": "tu@sekolah.sch.id", "headmaster_name": "Dra. Siti",
        "primary_color": color, "login_welcome_text": "Selamat datang di ruang ujian."
    })
}

#[tokio::test]
async fn role_matrix() {
    let app = TestApp::spawn().await;
    assert_role_matrix(
        &app,
        app.router(),
        Method::PUT,
        "/api/v1/admin/school-profile",
        Some(profile_body("#1F5C4A")),
        &[Role::SuperAdmin],
    )
    .await;
}

#[tokio::test]
async fn update_validates_contrast_and_changes_public_branding() {
    let app = TestApp::spawn().await;
    let cookie = admin(&app).await;

    let res = app
        .send(TestRequest::get("/api/v1/admin/school-profile").session(&cookie))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert_eq!(res.str("name"), "SMP Nusantara 1");
    assert_eq!(res.str("primary_color"), "#1f55d1");

    let res = app
        .send(
            TestRequest::put("/api/v1/admin/school-profile")
                .session(&cookie)
                .json(profile_body("#ffd700")),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.code(), Some("COLOR_CONTRAST_TOO_LOW"));
    assert_eq!(
        res.message(),
        Some("Warna ini terlalu terang/gelap untuk dibaca. Pilih warna lain.")
    );

    let mut bad = profile_body("#1F5C4A");
    bad["npsn"] = json!("12");
    bad["name"] = json!("  ");
    let res = app
        .send(
            TestRequest::put("/api/v1/admin/school-profile")
                .session(&cookie)
                .json(bad),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.field_message("name"), Some("Wajib diisi"));
    assert_eq!(res.field_message("npsn"), Some("NPSN harus 8 angka"));

    let before = app.send(TestRequest::get("/api/v1/public/branding")).await;
    let etag = before
        .headers
        .get(header::ETAG)
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    assert_eq!(
        before.headers.get(header::CACHE_CONTROL).unwrap(),
        "public, max-age=300"
    );
    let res = app
        .send(TestRequest::get("/api/v1/public/branding").header("if-none-match", &etag))
        .await;
    assert_eq!(res.status, StatusCode::NOT_MODIFIED);

    let res = app
        .send(
            TestRequest::put("/api/v1/admin/school-profile")
                .session(&cookie)
                .json(profile_body("#1F5C4A")),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert_eq!(res.str("primary_color"), "#1f5c4a", "disimpan huruf kecil");
    assert_eq!(res.str("npsn"), "20212345");

    // Public branding changes without a rebuild, and the ETag moves.
    let after = app
        .send(TestRequest::get("/api/v1/public/branding").header("if-none-match", &etag))
        .await;
    assert_eq!(after.status, StatusCode::OK);
    assert_eq!(after.str("name"), "SMP Harapan Bangsa");
    assert_eq!(after.str("primary_color"), "#1f5c4a");
    assert_eq!(
        after.str("login_welcome_text"),
        "Selamat datang di ruang ujian."
    );
    let me = app
        .send(TestRequest::get("/api/v1/me").session(&cookie))
        .await;
    assert_eq!(me.json.unwrap()["school"]["name"], "SMP Harapan Bangsa");

    let summary = app
        .send(TestRequest::get("/api/v1/admin/summary").session(&cookie))
        .await;
    assert_eq!(summary.json.unwrap()["checklist"]["profile_done"], true);
}

#[tokio::test]
async fn logo_upload_is_compressed_and_served_publicly() {
    let app = TestApp::spawn().await;
    let cookie = admin(&app).await;
    let original = png(1024, 512);

    let res = app
        .send(
            TestRequest::put("/api/v1/admin/school-profile/logo")
                .session(&cookie)
                .multipart_file("file", "logo.png", "image/png", &original),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let logo_url = res.str("logo_url").to_owned();
    let favicon_url = res.str("favicon_url").to_owned();
    assert!(logo_url.starts_with("/api/v1/public/images/branding/"));
    assert!(logo_url.ends_with("/logo.webp"));
    assert!(favicon_url.ends_with("/favicon-32.png"));

    let img = app.send(TestRequest::get(&logo_url)).await;
    assert_eq!(img.status, StatusCode::OK);
    assert_eq!(img.headers.get(header::CONTENT_TYPE).unwrap(), "image/webp");
    assert!(
        img.headers
            .get(header::CACHE_CONTROL)
            .unwrap()
            .to_str()
            .unwrap()
            .contains("immutable")
    );
    let decoded = image::load_from_memory(&img.bytes).unwrap();
    assert_eq!(
        (decoded.width(), decoded.height()),
        (512, 256),
        "logo dikecilkan ke 512 px"
    );
    assert_ne!(img.bytes, original, "file asli tidak disimpan");

    let fav = app.send(TestRequest::get(&favicon_url)).await;
    assert_eq!(fav.status, StatusCode::OK);
    assert_eq!(fav.headers.get(header::CONTENT_TYPE).unwrap(), "image/png");
    assert_eq!(image::load_from_memory(&fav.bytes).unwrap().width(), 32);

    // The store holds only derived files, never the original bytes.
    let key = logo_url.trim_start_matches("/api/v1/public/images/");
    let dir = app
        .config()
        .image_storage_dir
        .join(key)
        .parent()
        .unwrap()
        .to_path_buf();
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names, ["favicon-192.png", "favicon-32.png", "logo.webp"]);
    for name in &names {
        assert_ne!(std::fs::read(dir.join(name)).unwrap(), original);
    }

    // Branding exposes the URLs; keys outside `branding/` are never served.
    let branding = app.send(TestRequest::get("/api/v1/public/branding")).await;
    assert_eq!(branding.str("logo_url"), logo_url);
    assert_eq!(branding.str("favicon_url"), favicon_url);
    let res = app
        .send(TestRequest::get(
            "/api/v1/public/images/questions/x/logo.webp",
        ))
        .await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
    let res = app
        .send(TestRequest::get(
            "/api/v1/public/images/branding/nope/logo.webp",
        ))
        .await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);

    // Invalid format → VALIDATION_ERROR on `file`.
    let res = app
        .send(
            TestRequest::put("/api/v1/admin/school-profile/logo")
                .session(&cookie)
                .multipart_file(
                    "file",
                    "logo.svg",
                    "image/svg+xml",
                    b"<svg xmlns='http://www.w3.org/2000/svg'/>",
                ),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        res.field_message("file"),
        Some("Format harus JPG, PNG, atau WebP")
    );

    // Delete logo → URLs null, files removed.
    let res = app
        .send(TestRequest::delete("/api/v1/admin/school-profile/logo").session(&cookie))
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert!(res.json.as_ref().unwrap()["logo_url"].is_null());
    assert!(!dir.join("logo.webp").exists());
    let img = app.send(TestRequest::get(&logo_url)).await;
    assert_eq!(img.status, StatusCode::NOT_FOUND);

    // Login background: lossy WebP, max 1920 px.
    let res = app
        .send(
            TestRequest::put("/api/v1/admin/school-profile/login-background")
                .session(&cookie)
                .multipart_file("file", "bg.png", "image/png", &png(2400, 1200)),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let bg_url = res.str("login_bg_url").to_owned();
    let img = app.send(TestRequest::get(&bg_url)).await;
    let decoded = image::load_from_memory(&img.bytes).unwrap();
    assert_eq!((decoded.width(), decoded.height()), (1920, 960));
    let branding = app.send(TestRequest::get("/api/v1/public/branding")).await;
    assert_eq!(branding.str("login_bg_url"), bg_url);
}
