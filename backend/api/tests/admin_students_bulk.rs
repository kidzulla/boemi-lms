//! `POST /admin/students/import` and `POST /admin/students/bulk-update`
//! (S14, `docs/TRD.md` 6.12): dry run writes nothing, a saving request is
//! all-or-nothing, passwords never come back, every change is audited.

use axum::http::{Method, StatusCode};
use boemi_domain::auth::Role;
use boemi_test_support::{
    DEFAULT_PASSWORD, TestApp, TestRequest, TestResponse, assert_role_matrix, seed_class,
};
use serde_json::{Value, json};
use uuid::Uuid;

const IMPORT: &str = "/api/v1/admin/students/import";
const BULK_UPDATE: &str = "/api/v1/admin/students/bulk-update";
const PASSWORD: &str = "belajar-rajin7";

async fn admin(app: &TestApp) -> String {
    app.complete_setup().await;
    app.login("admin", DEFAULT_PASSWORD).await
}

fn item(class_id: Uuid, username: &str, nisn: Option<&str>) -> Value {
    json!({
        "full_name": format!("Siswa {username}"), "nisn": nisn, "class_id": class_id,
        "username": username, "password": PASSWORD
    })
}

async fn post(app: &TestApp, cookie: &str, path: &str, body: Value) -> TestResponse {
    app.send(TestRequest::post(path).session(cookie).json(body))
        .await
}

async fn import(app: &TestApp, cookie: &str, dry_run: bool, items: Vec<Value>) -> TestResponse {
    let body = json!({ "dry_run": dry_run, "import_id": Uuid::now_v7(), "items": items });
    post(app, cookie, IMPORT, body).await
}

async fn bulk_update(
    app: &TestApp,
    cookie: &str,
    dry_run: bool,
    items: Vec<Value>,
) -> TestResponse {
    let body = json!({ "dry_run": dry_run, "import_id": Uuid::now_v7(), "items": items });
    post(app, cookie, BULK_UPDATE, body).await
}

async fn student_count(app: &TestApp) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM users WHERE role = 'student'")
        .fetch_one(app.pool())
        .await
        .unwrap()
}

async fn audit_count(app: &TestApp, action: &str, source: &str) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM audit_logs WHERE action = $1 AND payload->>'source' = $2",
    )
    .bind(action)
    .bind(source)
    .fetch_one(app.pool())
    .await
    .unwrap()
}

/// `(nisn, class_id, full_name)` of a student by username.
async fn student(app: &TestApp, username: &str) -> (Option<String>, Option<Uuid>, String) {
    sqlx::query_as("SELECT nisn, class_id, full_name FROM users WHERE username = $1::citext")
        .bind(username)
        .fetch_one(app.pool())
        .await
        .unwrap()
}

/// `(index, field, message)` triples of a dry-run response.
fn errors(res: &TestResponse) -> Vec<(u64, String, String)> {
    res.json.as_ref().unwrap()["errors"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            (
                e["index"].as_u64().unwrap(),
                e["field"].as_str().unwrap().to_owned(),
                e["message"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

fn has_error(res: &TestResponse, index: u64, field: &str, message: &str) -> bool {
    errors(res)
        .iter()
        .any(|(i, f, m)| *i == index && f == field && m == message)
}

#[tokio::test]
async fn role_matrix() {
    let app = TestApp::spawn().await;
    let class_id = seed_class(&app, "7A", "2026/2027").await;
    let import_body = json!({
        "dry_run": true, "import_id": Uuid::now_v7(),
        "items": [item(class_id, "hana", None)]
    });
    assert_role_matrix(
        &app,
        app.router(),
        Method::POST,
        IMPORT,
        Some(import_body),
        &[Role::SuperAdmin],
    )
    .await;
    let update_body = json!({
        "dry_run": true, "import_id": Uuid::now_v7(),
        "items": [{ "username": "hana", "nisn": "0112345671" }]
    });
    assert_role_matrix(
        &app,
        app.router(),
        Method::POST,
        BULK_UPDATE,
        Some(update_body),
        &[Role::SuperAdmin],
    )
    .await;
}

#[tokio::test]
async fn import_saves_a_batch_and_students_can_log_in() {
    let app = TestApp::spawn().await;
    let cookie = admin(&app).await;
    let c7a = seed_class(&app, "VII A", "2026/2027").await;
    let c8a = seed_class(&app, "VIII A", "2026/2027").await;

    let res = import(
        &app,
        &cookie,
        false,
        vec![
            item(c7a, "agung.prayoga", None),
            item(c8a, "nada.handayani", Some("0112345671")),
            item(c8a, "nada.handayani2", Some("   ")),
        ],
    )
    .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    let body = res.json.as_ref().unwrap();
    assert_eq!(body["dry_run"], false);
    assert_eq!(body["saved"], 3);
    assert_eq!(body["ids"].as_array().unwrap().len(), 3);
    assert!(body["errors"].as_array().unwrap().is_empty());

    // ADR-12: nothing password-like ever comes back.
    let raw = body.to_string();
    assert!(!raw.contains("password"), "{raw}");
    assert!(!raw.contains(PASSWORD), "{raw}");
    assert!(!raw.contains("argon2"), "{raw}");

    assert_eq!(
        student(&app, "nada.handayani").await,
        (
            Some("0112345671".to_owned()),
            Some(c8a),
            "Siswa nada.handayani".to_owned()
        )
    );
    // Blank NISN is stored as NULL.
    assert_eq!(student(&app, "nada.handayani2").await.0, None);
    assert_eq!(audit_count(&app, "student.created", "bulk-import").await, 3);

    app.login("agung.prayoga", PASSWORD).await;
}

#[tokio::test]
async fn import_dry_run_reports_every_problem_and_writes_nothing() {
    let app = TestApp::spawn().await;
    let cookie = admin(&app).await;
    let c7a = seed_class(&app, "VII A", "2026/2027").await;
    let archived = seed_class(&app, "VII Z", "2026/2027").await;
    sqlx::query("UPDATE classes SET archived_at = now() WHERE id = $1")
        .bind(archived)
        .execute(app.pool())
        .await
        .unwrap();
    let res = import(
        &app,
        &cookie,
        false,
        vec![item(c7a, "sudah.ada", Some("0112345600"))],
    )
    .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    let before = student_count(&app).await;

    let res = import(
        &app,
        &cookie,
        true,
        vec![
            // 0: fine
            item(c7a, "baik", None),
            // 1: taken (case-insensitive) and not lowercase
            item(c7a, "Sudah.Ada", None),
            // 2: NISN held by an active student
            item(c7a, "nisn.dipakai", Some("0112345600")),
            // 3: nine digits
            item(c7a, "nisn.pendek", Some("011173224")),
            // 4 and 5: same username and NISN twice
            item(c7a, "kembar", Some("0112345699")),
            item(c7a, "kembar", Some("0112345699")),
            // 6: archived class, 7: unknown class
            item(archived, "kelas.arsip", None),
            item(Uuid::now_v7(), "kelas.tidak.ada", None),
            // 8: blank name, short username, short password
            json!({ "full_name": " ", "class_id": c7a, "username": "x", "password": "pendek" }),
        ],
    )
    .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let body = res.json.as_ref().unwrap();
    assert_eq!(body["dry_run"], true);
    assert_eq!(body["saved"], 0);
    assert!(body["ids"].as_array().unwrap().is_empty());

    assert!(!errors(&res).iter().any(|(i, _, _)| *i == 0));
    assert!(has_error(
        &res,
        1,
        "username",
        "Username sudah dipakai. Pilih username lain."
    ));
    assert!(has_error(
        &res,
        2,
        "nisn",
        "NISN sudah dipakai siswa aktif lain."
    ));
    assert!(has_error(&res, 3, "nisn", "NISN harus 10 angka."));
    for index in [4, 5] {
        assert!(has_error(
            &res,
            index,
            "username",
            "Username dipakai lebih dari satu baris."
        ));
        assert!(has_error(
            &res,
            index,
            "nisn",
            "NISN dipakai lebih dari satu baris."
        ));
    }
    for index in [6, 7] {
        assert!(has_error(
            &res,
            index,
            "class_id",
            "Kelas tidak aktif atau tidak ada"
        ));
    }
    assert!(has_error(&res, 8, "full_name", "Wajib diisi"));
    assert!(has_error(
        &res,
        8,
        "password",
        "Password minimal 8 karakter."
    ));
    assert!(
        errors(&res)
            .iter()
            .any(|(i, f, _)| *i == 8 && f == "username")
    );

    // Errors come back ordered by row.
    let indexes: Vec<u64> = errors(&res).iter().map(|(i, _, _)| *i).collect();
    let mut sorted = indexes.clone();
    sorted.sort_unstable();
    assert_eq!(indexes, sorted);

    assert_eq!(student_count(&app).await, before);
    assert_eq!(audit_count(&app, "student.created", "bulk-import").await, 1);
}

#[tokio::test]
async fn import_with_one_bad_row_saves_nothing() {
    let app = TestApp::spawn().await;
    let cookie = admin(&app).await;
    let c7a = seed_class(&app, "VII A", "2026/2027").await;

    let res = import(
        &app,
        &cookie,
        false,
        vec![
            item(c7a, "baik.satu", None),
            item(c7a, "nisn.pendek", Some("123")),
            item(c7a, "baik.dua", None),
        ],
    )
    .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.code(), Some("VALIDATION_ERROR"));
    assert_eq!(
        res.field_message("items[1].nisn"),
        Some("NISN harus 10 angka.")
    );
    assert_eq!(student_count(&app).await, 0);
    assert_eq!(audit_count(&app, "student.created", "bulk-import").await, 0);
}

#[tokio::test]
async fn import_row_limits() {
    let app = TestApp::spawn().await;
    let cookie = admin(&app).await;
    let c7a = seed_class(&app, "VII A", "2026/2027").await;
    let rows = |n: usize| -> Vec<Value> {
        (0..n)
            .map(|i| item(c7a, &format!("siswa{i:04}"), None))
            .collect()
    };

    let res = import(&app, &cookie, false, Vec::new()).await;
    assert_eq!(res.field_message("items"), Some("Jumlah baris harus 1–25."));

    let res = import(&app, &cookie, false, rows(26)).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.field_message("items"), Some("Jumlah baris harus 1–25."));

    let res = import(&app, &cookie, true, rows(1001)).await;
    assert_eq!(
        res.field_message("items"),
        Some("Jumlah baris harus 1–1000.")
    );

    let res = import(&app, &cookie, true, rows(1000)).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert!(errors(&res).is_empty());
    assert_eq!(student_count(&app).await, 0);

    let res = import(&app, &cookie, false, rows(25)).await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    assert_eq!(student_count(&app).await, 25);
}

/// ADR-14: an inactive student does not block its NISN.
#[tokio::test]
async fn import_may_reuse_the_nisn_of_an_inactive_student() {
    let app = TestApp::spawn().await;
    let cookie = admin(&app).await;
    let c7a = seed_class(&app, "VII A", "2026/2027").await;
    let res = import(
        &app,
        &cookie,
        false,
        vec![item(c7a, "salah.input", Some("0112345671"))],
    )
    .await;
    let id = res.json.as_ref().unwrap()["ids"][0]
        .as_str()
        .unwrap()
        .to_owned();
    let res = app
        .send(
            TestRequest::post(&format!("/api/v1/admin/students/{id}/deactivate")).session(&cookie),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);

    let res = import(
        &app,
        &cookie,
        false,
        vec![item(c7a, "yang.benar", Some("0112345671"))],
    )
    .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
}

#[tokio::test]
async fn bulk_update_fills_nisn_moves_class_and_renames() {
    let app = TestApp::spawn().await;
    let cookie = admin(&app).await;
    let c7a = seed_class(&app, "VII A", "2026/2027").await;
    let c7b = seed_class(&app, "VII B", "2026/2027").await;
    let res = import(
        &app,
        &cookie,
        false,
        vec![
            item(c7a, "agung", None),
            item(c7a, "bela", Some("0112345601")),
            item(c7a, "citra", None),
            item(c7a, "dodi", Some("0112345604")),
        ],
    )
    .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    let session = app.login("agung", PASSWORD).await;

    let items = vec![
        // fill NISN (username matched case-insensitively)
        json!({ "username": "Agung", "nisn": "0112345600" }),
        // clear NISN
        json!({ "username": "bela", "nisn": "" }),
        // move class and rename
        json!({ "username": "citra", "class_id": c7b, "full_name": " Citra Lestari " }),
        // same value as now: skipped
        json!({ "username": "dodi", "nisn": "0112345604" }),
    ];

    // Dry run: no problems, nothing written.
    let res = bulk_update(&app, &cookie, true, items.clone()).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert!(errors(&res).is_empty(), "{:?}", res.json);
    assert_eq!(student(&app, "agung").await.0, None);

    let res = bulk_update(&app, &cookie, false, items).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let body = res.json.as_ref().unwrap();
    assert_eq!(body["saved"], 3, "unchanged row is skipped");
    assert_eq!(body["ids"].as_array().unwrap().len(), 3);

    assert_eq!(
        student(&app, "agung").await.0,
        Some("0112345600".to_owned())
    );
    assert_eq!(student(&app, "bela").await.0, None);
    assert_eq!(
        student(&app, "citra").await,
        (None, Some(c7b), "Citra Lestari".to_owned())
    );
    assert_eq!(audit_count(&app, "student.updated", "bulk-update").await, 3);

    // Password untouched: the student still logs in with the old one, and
    // the session opened before the update keeps working.
    app.login("agung", PASSWORD).await;
    let res = app
        .send(TestRequest::get("/api/v1/me").session(&session))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
}

#[tokio::test]
async fn bulk_update_rejects_the_whole_request_on_any_problem() {
    let app = TestApp::spawn().await;
    let cookie = admin(&app).await;
    let c7a = seed_class(&app, "VII A", "2026/2027").await;
    let archived = seed_class(&app, "VII Z", "2026/2027").await;
    sqlx::query("UPDATE classes SET archived_at = now() WHERE id = $1")
        .bind(archived)
        .execute(app.pool())
        .await
        .unwrap();
    let res = import(
        &app,
        &cookie,
        false,
        vec![
            item(c7a, "agung", None),
            item(c7a, "bela", Some("0112345601")),
            item(c7a, "citra", None),
            item(c7a, "dodi", None),
        ],
    )
    .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);

    let items = vec![
        // 0: fine
        json!({ "username": "agung", "nisn": "0112345600" }),
        // 1: unknown username
        json!({ "username": "tidak.ada", "nisn": "0112345610" }),
        // 2: exists but is not a student
        json!({ "username": "admin", "full_name": "Bukan Siswa" }),
        // 3: NISN held by bela, who is not part of this request
        json!({ "username": "citra", "nisn": "0112345601" }),
        // 4: bad NISN format; 4 and 5: same username twice; 5: archived class
        json!({ "username": "dodi", "nisn": "12" }),
        json!({ "username": "dodi", "class_id": archived }),
    ];
    let res = bulk_update(&app, &cookie, true, items.clone()).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert!(!errors(&res).iter().any(|(i, _, _)| *i == 0));
    for index in [1, 2] {
        assert!(has_error(
            &res,
            index,
            "username",
            "Siswa dengan username ini tidak ditemukan."
        ));
    }
    assert!(has_error(
        &res,
        3,
        "nisn",
        "NISN sudah dipakai siswa aktif lain."
    ));
    assert!(has_error(&res, 4, "nisn", "NISN harus 10 angka."));
    for index in [4, 5] {
        assert!(has_error(
            &res,
            index,
            "username",
            "Username dipakai lebih dari satu baris."
        ));
    }
    assert!(has_error(
        &res,
        5,
        "class_id",
        "Kelas tidak aktif atau tidak ada"
    ));

    let res = bulk_update(&app, &cookie, false, items).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        res.field_message("items[1].username"),
        Some("Siswa dengan username ini tidak ditemukan.")
    );
    assert_eq!(student(&app, "agung").await.0, None, "nothing was saved");
    assert_eq!(audit_count(&app, "student.updated", "bulk-update").await, 0);

    // Two rows ending up with the same NISN are both refused.
    let res = bulk_update(
        &app,
        &cookie,
        true,
        vec![
            json!({ "username": "agung", "nisn": "0112345650" }),
            json!({ "username": "citra", "nisn": "0112345650" }),
        ],
    )
    .await;
    for index in [0, 1] {
        assert!(has_error(
            &res,
            index,
            "nisn",
            "NISN dipakai lebih dari satu baris."
        ));
    }

    let res = bulk_update(&app, &cookie, false, Vec::new()).await;
    assert_eq!(
        res.field_message("items"),
        Some("Jumlah baris harus 1–1000.")
    );
}

/// NISN is judged on the final state, so a swap inside one request works.
#[tokio::test]
async fn bulk_update_can_swap_nisn_between_two_students() {
    let app = TestApp::spawn().await;
    let cookie = admin(&app).await;
    let c8a = seed_class(&app, "VIII A", "2026/2027").await;
    let res = import(
        &app,
        &cookie,
        false,
        vec![
            item(c8a, "reva", Some("0121706142")),
            item(c8a, "siti", Some("0121706143")),
        ],
    )
    .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);

    let res = bulk_update(
        &app,
        &cookie,
        false,
        vec![
            json!({ "username": "reva", "nisn": "0121706143" }),
            json!({ "username": "siti", "nisn": "0121706142" }),
        ],
    )
    .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert_eq!(res.json.as_ref().unwrap()["saved"], 2);
    assert_eq!(student(&app, "reva").await.0, Some("0121706143".to_owned()));
    assert_eq!(student(&app, "siti").await.0, Some("0121706142".to_owned()));
}
