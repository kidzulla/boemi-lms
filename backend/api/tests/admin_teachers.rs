//! `/admin/teachers` (FR-43, FR-45, FR-47, `docs/TRD.md` 6.10): username
//! conflicts, WEAK_PASSWORD, self-deactivation, closing active rooms through
//! `finalize_attempt`.

use axum::http::{Method, StatusCode};
use boemi_domain::auth::Role;
use boemi_test_support::{DEFAULT_PASSWORD, TestApp, TestRequest, UserBuilder, assert_role_matrix};
use serde_json::json;
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

async fn admin(app: &TestApp) -> String {
    app.complete_setup().await;
    app.login("admin", DEFAULT_PASSWORD).await
}

fn teacher_body(username: &str) -> serde_json::Value {
    json!({ "full_name": "Yuni Andriani, S.Pd.", "username": username, "password": "kapurtulis-27" })
}

async fn create_teacher(app: &TestApp, cookie: &str, username: &str) -> Uuid {
    let res = app
        .send(
            TestRequest::post("/api/v1/admin/teachers")
                .session(cookie)
                .json(teacher_body(username)),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    res.str("id").parse().unwrap()
}

/// An active room with two questions and one running attempt that has one
/// correct answer saved. Returns (room_id, attempt_id).
async fn active_room_with_attempt(
    pool: &PgPool,
    teacher_id: Uuid,
    student_id: Uuid,
    class_id: Uuid,
    title: &str,
) -> (Uuid, Uuid) {
    let subject_id = Uuid::now_v7();
    sqlx::query("INSERT INTO subjects (id, name) VALUES ($1, $2)")
        .bind(subject_id)
        .bind(format!("Mapel {title}"))
        .execute(pool)
        .await
        .unwrap();
    let room_id = Uuid::now_v7();
    let simple = room_id.simple().to_string();
    let code: String = simple[simple.len() - 6..].to_uppercase();
    sqlx::query(
        "INSERT INTO rooms (id, teacher_id, subject_id, code, title, duration_minutes, status, question_count, locked_at, activated_at)
         VALUES ($1, $2, $3, $4, $5, 30, 'active', 2, now(), now())",
    )
    .bind(room_id)
    .bind(teacher_id)
    .bind(subject_id)
    .bind(code)
    .bind(title)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO room_target_classes (room_id, class_id) VALUES ($1, $2)")
        .bind(room_id)
        .bind(class_id)
        .execute(pool)
        .await
        .unwrap();
    let mut correct_option = Uuid::nil();
    let mut question_ids = Vec::new();
    for pos in 1..=2 {
        let qid = Uuid::now_v7();
        question_ids.push(qid);
        sqlx::query(
            "INSERT INTO questions (id, room_id, position, body) VALUES ($1, $2, $3, 'Soal')",
        )
        .bind(qid)
        .bind(room_id)
        .bind(pos)
        .execute(pool)
        .await
        .unwrap();
        for (opos, correct) in [(1, true), (2, false)] {
            let oid = Uuid::now_v7();
            if pos == 1 && correct {
                correct_option = oid;
            }
            sqlx::query("INSERT INTO question_options (id, question_id, position, body, is_correct) VALUES ($1, $2, $3, 'Opsi', $4)")
                .bind(oid)
                .bind(qid)
                .bind(opos)
                .bind(correct)
                .execute(pool)
                .await
                .unwrap();
        }
    }
    let attempt_id = Uuid::now_v7();
    let now = OffsetDateTime::now_utc();
    sqlx::query(
        "INSERT INTO attempts (id, room_id, student_id, class_id_snapshot, started_at, deadline_at, total_questions, question_order, option_order, active_session_id)
         VALUES ($1, $2, $3, $4, $5, $6, 2, $7, '{}'::jsonb, $8)",
    )
    .bind(attempt_id)
    .bind(room_id)
    .bind(student_id)
    .bind(class_id)
    .bind(now)
    .bind(now + time::Duration::minutes(30))
    .bind(&question_ids)
    .bind(Uuid::now_v7())
    .execute(pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO attempt_answers (attempt_id, question_id, option_id, client_seq) VALUES ($1, $2, $3, 1)")
        .bind(attempt_id)
        .bind(question_ids[0])
        .bind(correct_option)
        .execute(pool)
        .await
        .unwrap();
    (room_id, attempt_id)
}

#[tokio::test]
async fn role_matrix() {
    let app = TestApp::spawn().await;
    assert_role_matrix(
        &app,
        app.router(),
        Method::POST,
        "/api/v1/admin/teachers",
        Some(teacher_body("yuni")),
        &[Role::SuperAdmin],
    )
    .await;
    assert_role_matrix(
        &app,
        app.router(),
        Method::GET,
        "/api/v1/admin/teachers",
        None,
        &[Role::SuperAdmin],
    )
    .await;
}

#[tokio::test]
async fn create_validates_and_teacher_can_login() {
    let app = TestApp::spawn().await;
    let cookie = admin(&app).await;

    let res = app
        .send(
            TestRequest::post("/api/v1/admin/teachers")
                .session(&cookie)
                .json(json!({
                    "full_name": "", "username": "Yuni", "password": "pendek"
                })),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.code(), Some("VALIDATION_ERROR"));
    assert_eq!(res.field_message("full_name"), Some("Wajib diisi"));
    assert!(res.field_message("username").is_some());

    let mut body = teacher_body("yuni.andriani");
    body["password"] = json!("1234567");
    let res = app
        .send(
            TestRequest::post("/api/v1/admin/teachers")
                .session(&cookie)
                .json(body),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.code(), Some("WEAK_PASSWORD"));
    assert_eq!(res.message(), Some("Password minimal 8 karakter."));

    let res = app
        .send(
            TestRequest::post("/api/v1/admin/teachers")
                .session(&cookie)
                .json(teacher_body("yuni.andriani")),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    let body = res.json.clone().unwrap();
    assert!(
        body.get("password").is_none() && body.get("password_hash").is_none(),
        "server tidak mengembalikan password"
    );
    assert_eq!(body["status"], "active");
    assert_eq!(body["active_rooms"], 0);
    assert_eq!(body["teaching"].as_array().unwrap().len(), 0);
    app.login("yuni.andriani", "kapurtulis-27").await;

    // Username conflict (case-insensitive, citext) → per-field message.
    let res = app
        .send(
            TestRequest::post("/api/v1/admin/teachers")
                .session(&cookie)
                .json(teacher_body("Yuni.Andriani".to_lowercase().as_str())),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.code(), Some("VALIDATION_ERROR"));
    assert_eq!(
        res.field_message("username"),
        Some("Username sudah dipakai. Pilih username lain.")
    );
    // Also against the super admin's own username.
    let res = app
        .send(
            TestRequest::post("/api/v1/admin/teachers")
                .session(&cookie)
                .json(teacher_body("admin")),
        )
        .await;
    assert_eq!(
        res.field_message("username"),
        Some("Username sudah dipakai. Pilih username lain.")
    );

    // Rename to a taken username is refused the same way.
    let other = create_teacher(&app, &cookie, "budi").await;
    let res = app
        .send(
            TestRequest::patch(&format!("/api/v1/admin/teachers/{other}"))
                .session(&cookie)
                .json(json!({ "username": "yuni.andriani" })),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        res.field_message("username"),
        Some("Username sudah dipakai. Pilih username lain.")
    );
}

#[tokio::test]
async fn super_admin_cannot_deactivate_self() {
    let app = TestApp::spawn().await;
    let cookie = admin(&app).await;
    let me = app
        .send(TestRequest::get("/api/v1/me").session(&cookie))
        .await;
    let my_id = me.str("id").to_owned();
    let res = app
        .send(
            TestRequest::post(&format!("/api/v1/admin/teachers/{my_id}/deactivate"))
                .session(&cookie)
                .json(json!({})),
        )
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.code(), Some("CANNOT_MODIFY_SELF"));
    assert_eq!(
        res.message(),
        Some("Akun super admin tidak bisa dinonaktifkan.")
    );
    // And the super admin is not reachable as a "teacher" at all.
    let res = app
        .send(TestRequest::get(&format!("/api/v1/admin/teachers/{my_id}")).session(&cookie))
        .await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn deactivate_without_rooms_and_reset_password() {
    let app = TestApp::spawn().await;
    let cookie = admin(&app).await;
    let id = create_teacher(&app, &cookie, "yuni").await;
    let router = app.router();
    let session = app.login("yuni", "kapurtulis-27").await;

    let res = app
        .send(
            TestRequest::post(&format!("/api/v1/admin/teachers/{id}/reset-password"))
                .session(&cookie)
                .json(json!({ "password": "short" })),
        )
        .await;
    assert_eq!(res.code(), Some("WEAK_PASSWORD"));
    let res = app
        .send(
            TestRequest::post(&format!("/api/v1/admin/teachers/{id}/reset-password"))
                .session(&cookie)
                .json(json!({ "password": "sandi-baru-99" })),
        )
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    let res = app
        .send_via(
            router.clone(),
            TestRequest::get("/api/v1/me").session(&session),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED, "reset menghapus sesi");
    let session = app.login("yuni", "sandi-baru-99").await;

    let res = app
        .send(
            TestRequest::post(&format!("/api/v1/admin/teachers/{id}/deactivate"))
                .session(&cookie)
                .json(json!({})),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert_eq!(res.str("status"), "inactive");
    assert_eq!(res.i64("closed_rooms"), 0);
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
                .json(json!({ "username": "yuni", "password": "sandi-baru-99" })),
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);

    let res = app
        .send(TestRequest::post(&format!("/api/v1/admin/teachers/{id}/activate")).session(&cookie))
        .await;
    assert_eq!(res.str("status"), "active");
    app.login("yuni", "sandi-baru-99").await;
}

#[tokio::test]
async fn deactivating_teacher_with_active_rooms_closes_them_via_finalize_attempt() {
    let app = TestApp::spawn().await;
    let cookie = admin(&app).await;
    let teacher_id = create_teacher(&app, &cookie, "intan").await;
    let class_res = app
        .send(
            TestRequest::post("/api/v1/admin/classes")
                .session(&cookie)
                .json(json!({ "name": "8A", "academic_year": "2026/2027" })),
        )
        .await;
    let class_id: Uuid = class_res.str("id").parse().unwrap();
    let student = UserBuilder::new(Role::Student)
        .username("siswa.8a")
        .nisn("0112345671")
        .class_id(class_id)
        .insert(&app)
        .await;
    let (room_a, attempt_a) =
        active_room_with_attempt(app.pool(), teacher_id, student.id, class_id, "UTS IPA").await;
    let (room_b, _) = active_room_with_attempt(
        app.pool(),
        teacher_id,
        student.id,
        class_id,
        "Kuis Informatika",
    )
    .await;

    // Detail lists both rooms with progress for the confirmation dialog.
    let res = app
        .send(TestRequest::get(&format!("/api/v1/admin/teachers/{teacher_id}")).session(&cookie))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let body = res.json.clone().unwrap();
    assert_eq!(body["active_rooms"], 2);
    let rooms = body["active_rooms_detail"].as_array().unwrap();
    assert_eq!(rooms.len(), 2);
    assert_eq!(rooms[0]["submitted"], 0);
    assert_eq!(rooms[0]["expected"], 1);

    // Without confirmation the request is refused.
    let res = app
        .send(
            TestRequest::post(&format!("/api/v1/admin/teachers/{teacher_id}/deactivate"))
                .session(&cookie)
                .json(json!({ "close_active_rooms": false })),
        )
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.code(), Some("TEACHER_HAS_ACTIVE_ROOMS"));
    assert_eq!(
        res.message(),
        Some(
            "Guru ini masih punya 2 room aktif. Room tersebut akan ditutup dan jawaban siswa dikirim. Lanjutkan?"
        )
    );

    let res = app
        .send(
            TestRequest::post(&format!("/api/v1/admin/teachers/{teacher_id}/deactivate"))
                .session(&cookie)
                .json(json!({ "close_active_rooms": true })),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    assert_eq!(res.i64("closed_rooms"), 2);
    assert_eq!(res.str("status"), "inactive");

    for room in [room_a, room_b] {
        let (status, closed_at): (String, Option<OffsetDateTime>) =
            sqlx::query_as("SELECT status::text, closed_at FROM rooms WHERE id = $1")
                .bind(room)
                .fetch_one(app.pool())
                .await
                .unwrap();
        assert_eq!(status, "closed");
        assert!(closed_at.is_some());
    }
    let (submitted_at, reason, correct, score): (Option<OffsetDateTime>, Option<String>, Option<i32>, Option<i32>) =
        sqlx::query_as("SELECT submitted_at, submit_reason::text, correct_count, score FROM attempts WHERE id = $1")
            .bind(attempt_a)
            .fetch_one(app.pool())
            .await
            .unwrap();
    assert!(
        submitted_at.is_some(),
        "attempt berjalan harus dikirim lewat finalize_attempt"
    );
    assert_eq!(reason.as_deref(), Some("room_closed"));
    assert_eq!(correct, Some(1));
    assert_eq!(score, Some(50), "1 dari 2 benar");

    let actions: Vec<String> =
        sqlx::query_scalar("SELECT action FROM audit_logs ORDER BY created_at")
            .fetch_all(app.pool())
            .await
            .unwrap();
    assert_eq!(actions.iter().filter(|a| *a == "room.closed").count(), 2);
    assert_eq!(
        actions.iter().filter(|a| *a == "attempt.submitted").count(),
        2
    );
    assert!(actions.contains(&"teacher.deactivated".to_owned()));

    // Idempotent: deactivating again closes nothing and still succeeds.
    let res = app
        .send(
            TestRequest::post(&format!("/api/v1/admin/teachers/{teacher_id}/deactivate"))
                .session(&cookie)
                .json(json!({})),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.i64("closed_rooms"), 0);
}
