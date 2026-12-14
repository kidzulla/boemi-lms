//! `GET /teacher/school-letterhead` (S21, FR-109): teacher-only letterhead
//! data for the exported question sheet.

use axum::http::{Method, StatusCode};
use boemi_domain::auth::Role;
use boemi_test_support::{
    DEFAULT_PASSWORD, TestApp, TestRequest, assert_role_matrix, teacher_with_assignment,
};
use serde_json::{Value, json};

const PATH: &str = "/api/v1/teacher/school-letterhead";

#[tokio::test]
async fn role_matrix() {
    let app = TestApp::spawn().await;
    assert_role_matrix(
        &app,
        app.router(),
        Method::GET,
        PATH,
        None,
        &[Role::Teacher],
    )
    .await;
}

#[tokio::test]
async fn returns_only_the_printed_fields_from_the_school_profile() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let admin = app.login("admin", DEFAULT_PASSWORD).await;
    let teacher = teacher_with_assignment(&app, "guru.kop").await;

    // Fresh install: only the name is known, the rest is null.
    let res = app
        .send(TestRequest::get(PATH).session(&teacher.cookie))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let body = res.json.unwrap();
    assert_eq!(body["name"], "SMP Nusantara 1");
    for field in ["npsn", "address", "phone", "logo_url"] {
        assert_eq!(body[field], Value::Null, "{field}");
    }

    let res = app
        .send(
            TestRequest::put("/api/v1/admin/school-profile")
                .session(&admin)
                .json(json!({
                    "name": "SMP Harapan Bangsa", "npsn": "20212345", "address": "Jl. Raya 12",
                    "phone": "0263 321456", "email": "tu@sekolah.sch.id",
                    "headmaster_name": "Dra. Siti", "primary_color": "#1F5C4A",
                    "login_welcome_text": "Selamat datang di ruang ujian."
                })),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);

    let res = app
        .send(TestRequest::get(PATH).session(&teacher.cookie))
        .await;
    assert_eq!(res.status, StatusCode::OK);
    let body = res.json.unwrap();
    assert_eq!(body["name"], "SMP Harapan Bangsa");
    assert_eq!(body["npsn"], "20212345");
    assert_eq!(body["address"], "Jl. Raya 12");
    assert_eq!(body["phone"], "0263 321456");

    // Nothing beyond what is printed on the sheet.
    let keys: Vec<&str> = body
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(keys, ["address", "logo_url", "name", "npsn", "phone"]);
}
