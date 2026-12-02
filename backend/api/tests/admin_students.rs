//! `/admin/students` (FR-44–FR-47): NISN rules (optional), class required, move class,
//! deactivate removes sessions, reset password.

use axum::http::{Method, StatusCode};
use boemi_domain::auth::Role;
use boemi_test_support::{DEFAULT_PASSWORD, TestApp, TestRequest, assert_role_matrix};
use serde_json::json;
use uuid::Uuid;

async fn admin(app: &TestApp) -> String {
    app.complete_setup().await;
    app.login("admin", DEFAULT_PASSWORD).await
}

async fn class(app: &TestApp, cookie: &str, name: &str) -> Uuid {
    let res = app
        .send(
            TestRequest::post("/api/v1/admin/classes")
                .session(cookie)
                .json(json!({ "name": name, "academic_year": "2026/2027" })),
        )
        .await;
    res.str("id").parse().unwrap()
}

fn student_body(class_id: Uuid, username: &str, nisn: &str) -> serde_json::Value {
    json!({
        "full_name": "Hana Kartika", "nisn": nisn, "class_id": class_id,
        "username": username, "password": "belajar-rajin7"
    })
}

#[tokio::test]
async fn role_matrix() {
    let app = TestApp::spawn().await;
    assert_role_matrix(
        &app,
        app.router(),
        Method::GET,
        "/api/v1/admin/students",
        None,
        &[Role::SuperAdmin],
    )
    .await;
}

/// NISN is optional: a student may be created without one (blank or absent),
/// it can be filled in later via PATCH, and cleared again with "".
#[tokio::test]
async fn nisn_is_optional_and_can_be_filled_in_later() {
    let app = TestApp::spawn().await;
    let cookie = admin(&app).await;
    let c7a = class(&app, &cookie, "7A").await;

    // Blank NISN → stored as null.
    let res = app
        .send(
            TestRequest::post("/api/v1/admin/students")
                .session(&cookie)
                .json(student_body(c7a, "hana", "   ")),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    assert!(res.json.as_ref().unwrap()["nisn"].is_null());
    let hana: Uuid = res.str("id").parse().unwrap();

    // Field omitted entirely → also fine; two students without NISN coexist.
    let res = app
        .send(
            TestRequest::post("/api/v1/admin/students")
                .session(&cookie)
                .json(json!({
                    "full_name": "Budi Santoso", "class_id": c7a,
                    "username": "budi", "password": "belajar-rajin7"
                })),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    assert!(res.json.as_ref().unwrap()["nisn"].is_null());

    // Editing other fields keeps NISN empty.
    let res = app
        .send(
            TestRequest::patch(&format!("/api/v1/admin/students/{hana}"))
                .session(&cookie)
                .json(json!({ "full_name": "Hana K." })),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert!(res.json.as_ref().unwrap()["nisn"].is_null());

    // Filled in later; still validated.
    let patch = |nisn: &str| {
        TestRequest::patch(&format!("/api/v1/admin/students/{hana}"))
            .session(&cookie)
            .json(json!({ "nisn": nisn }))
    };
    let res = app.send(patch("123")).await;
    assert_eq!(res.field_message("nisn"), Some("NISN harus 10 angka."));
    let res = app.send(patch("0112345760")).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert_eq!(res.str("nisn"), "0112345760");

    // Cleared again with an empty string.
    let res = app.send(patch("")).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert!(res.json.as_ref().unwrap()["nisn"].is_null());
}

#[tokio::test]
async fn create_requires_valid_nisn_class_and_password() {
    let app = TestApp::spawn().await;
    let cookie = admin(&app).await;
    let c7a = class(&app, &cookie, "7A").await;

    // NISN format.
    let res = app
        .send(
            TestRequest::post("/api/v1/admin/students")
                .session(&cookie)
                .json(student_body(c7a, "hana", "belajar")),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.field_message("nisn"), Some("NISN harus 10 angka."));

    // Unknown / archived class.
    let res = app
        .send(
            TestRequest::post("/api/v1/admin/students")
                .session(&cookie)
                .json(student_body(Uuid::now_v7(), "hana", "0112345740")),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        res.field_message("class_id"),
        Some("Kelas tidak aktif atau tidak ada")
    );

    // Short password → WEAK_PASSWORD with the standard copy.
    let mut body = student_body(c7a, "hana", "0112345740");
    body["password"] = json!("pendek");
    let res = app
        .send(
            TestRequest::post("/api/v1/admin/students")
                .session(&cookie)
                .json(body),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.code(), Some("WEAK_PASSWORD"));
    assert_eq!(res.message(), Some("Password minimal 8 karakter."));

    // OK: response never carries the password, and the student can log in.
    let res = app
        .send(
            TestRequest::post("/api/v1/admin/students")
                .session(&cookie)
                .json(student_body(c7a, "hana.kartika", "0112345740")),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    let body = res.json.clone().unwrap();
    assert!(body.get("password").is_none() && body.get("password_hash").is_none());
    assert_eq!(body["class_name"], "7A");
    assert_eq!(body["nisn"], "0112345740");
    let student_id: Uuid = res.str("id").parse().unwrap();
    app.login("hana.kartika", "belajar-rajin7").await;

    // Username and NISN are unique.
    let res = app
        .send(
            TestRequest::post("/api/v1/admin/students")
                .session(&cookie)
                .json(student_body(c7a, "hana.kartika", "0112345741")),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        res.field_message("username"),
        Some("Username sudah dipakai. Pilih username lain.")
    );
    let res = app
        .send(
            TestRequest::post("/api/v1/admin/students")
                .session(&cookie)
                .json(student_body(c7a, "hana2", "0112345740")),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        res.field_message("nisn"),
        Some("NISN sudah dipakai siswa aktif lain.")
    );

    // Move class via PATCH, list filtered by class.
    let c7b = class(&app, &cookie, "7B").await;
    let res = app
        .send(
            TestRequest::patch(&format!("/api/v1/admin/students/{student_id}"))
                .session(&cookie)
                .json(json!({ "class_id": c7b })),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert_eq!(res.str("class_name"), "7B");
    let res = app
        .send(TestRequest::get(&format!("/api/v1/admin/students?class_id={c7a}")).session(&cookie))
        .await;
    assert_eq!(res.json.as_ref().unwrap()["meta"]["total"], 0);
    let res = app
        .send(
            TestRequest::get(&format!(
                "/api/v1/admin/students?class_id={c7b}&q=0112345740"
            ))
            .session(&cookie),
        )
        .await;
    assert_eq!(
        res.json.as_ref().unwrap()["meta"]["total"],
        1,
        "cari berdasarkan NISN"
    );
}

#[tokio::test]
async fn deactivate_and_reset_password_remove_sessions() {
    let app = TestApp::spawn().await;
    let cookie = admin(&app).await;
    let c7a = class(&app, &cookie, "7A").await;
    let res = app
        .send(
            TestRequest::post("/api/v1/admin/students")
                .session(&cookie)
                .json(student_body(c7a, "hana", "0112345740")),
        )
        .await;
    let id: Uuid = res.str("id").parse().unwrap();
    let router = app.router();

    // Reset password: old session dies, old password stops working.
    let old_session = app.login("hana", "belajar-rajin7").await;
    let res = app
        .send_via(
            router.clone(),
            TestRequest::get("/api/v1/me").session(&old_session),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    let res = app
        .send(
            TestRequest::post(&format!("/api/v1/admin/students/{id}/reset-password"))
                .session(&cookie)
                .json(json!({ "password": "sandi-baru-99" })),
        )
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{:?}", res.json);
    let res = app
        .send_via(
            router.clone(),
            TestRequest::get("/api/v1/me").session(&old_session),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED, "sesi lama harus mati");
    let res = app
        .send(
            TestRequest::post("/api/v1/auth/login")
                .json(json!({ "username": "hana", "password": "belajar-rajin7" })),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    let session = app.login("hana", "sandi-baru-99").await;

    // Deactivate: session gone, login refused, history untouched (FR-47).
    let res = app
        .send(
            TestRequest::post(&format!("/api/v1/admin/students/{id}/deactivate")).session(&cookie),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert_eq!(res.str("status"), "inactive");
    let res = app
        .send_via(
            router.clone(),
            TestRequest::get("/api/v1/me").session(&session),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    let res = app
        .send(
            TestRequest::post("/api/v1/auth/login")
                .json(json!({ "username": "hana", "password": "sandi-baru-99" })),
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);

    let res = app
        .send(TestRequest::get("/api/v1/admin/students?status=inactive").session(&cookie))
        .await;
    assert_eq!(res.json.as_ref().unwrap()["count_inactive"], 1);

    // Reactivate.
    let res = app
        .send(TestRequest::post(&format!("/api/v1/admin/students/{id}/activate")).session(&cookie))
        .await;
    assert_eq!(res.str("status"), "active");
    app.login("hana", "sandi-baru-99").await;
}

/// ADR-14: NISN is unique among *active* students only, so a duplicate or
/// mistyped account is deactivated (no delete) and its NISN freed.
#[tokio::test]
async fn nisn_unique_among_active_students_only() {
    let app = TestApp::spawn().await;
    let cookie = admin(&app).await;
    let c7a = class(&app, &cookie, "7A").await;

    let create = |username: &'static str, nisn: &'static str| {
        TestRequest::post("/api/v1/admin/students")
            .session(&cookie)
            .json(student_body(c7a, username, nisn))
    };

    // Duplicate account: refused while the first one is active.
    let res = app.send(create("hana", "0112345740")).await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    let dup: Uuid = res.str("id").parse().unwrap();
    let res = app.send(create("hana.k", "0112345740")).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        res.field_message("nisn"),
        Some("NISN sudah dipakai siswa aktif lain.")
    );

    // Deactivating the duplicate frees its NISN.
    let res = app
        .send(
            TestRequest::post(&format!("/api/v1/admin/students/{dup}/deactivate")).session(&cookie),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let res = app.send(create("hana.k", "0112345740")).await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    let real: Uuid = res.str("id").parse().unwrap();

    // Reactivating the duplicate now collides with the active account.
    let res = app
        .send(TestRequest::post(&format!("/api/v1/admin/students/{dup}/activate")).session(&cookie))
        .await;
    assert_eq!(
        res.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "{:?}",
        res.json
    );
    assert_eq!(
        res.field_message("nisn"),
        Some(
            "NISN siswa ini sudah dipakai siswa aktif lain. Ubah NISN-nya dulu sebelum mengaktifkan."
        )
    );
    let res = app
        .send(TestRequest::get(&format!("/api/v1/admin/students/{dup}")).session(&cookie))
        .await;
    assert_eq!(
        res.str("status"),
        "inactive",
        "aktivasi gagal tidak boleh mengubah status"
    );

    // An inactive account may be edited to a NISN held by an active one...
    let res = app.send(create("budi", "0112345799")).await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);

    let res = app
        .send(
            TestRequest::patch(&format!("/api/v1/admin/students/{dup}"))
                .session(&cookie)
                .json(json!({ "nisn": "0112345799" })),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);

    // ...but an active account may not.
    let res = app
        .send(
            TestRequest::patch(&format!("/api/v1/admin/students/{real}"))
                .session(&cookie)
                .json(json!({ "nisn": "0112345799" })),
        )
        .await;
    assert_eq!(
        res.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "{:?}",
        res.json
    );
    assert_eq!(
        res.field_message("nisn"),
        Some("NISN sudah dipakai siswa aktif lain.")
    );

    // After fixing the duplicate's NISN to a free one, it can be reactivated.
    let res = app
        .send(
            TestRequest::patch(&format!("/api/v1/admin/students/{dup}"))
                .session(&cookie)
                .json(json!({ "nisn": "0112345788" })),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let res = app
        .send(TestRequest::post(&format!("/api/v1/admin/students/{dup}/activate")).session(&cookie))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert_eq!(res.str("status"), "active");
}
