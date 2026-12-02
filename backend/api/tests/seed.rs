//! Seed profiles (`docs/TRD.md` 15): deterministic, refuse to run twice,
//! accounts can log in.

use axum::http::StatusCode;
use boemi_api::seed::{self, DEV_PASSWORD, Profile, SeedDeps};
use boemi_test_support::{TestApp, TestRequest};

fn deps(app: &TestApp) -> SeedDeps<'_> {
    SeedDeps {
        hasher: &app.state().hasher,
        images: &app.state().images,
        processor: &app.state().image_processor,
    }
}

#[tokio::test]
async fn test_profile_seeds_school_accounts_and_logins() {
    let app = TestApp::spawn().await;
    let summary = seed::run(app.pool(), &deps(&app), Profile::Test)
        .await
        .unwrap();
    assert_eq!(summary.teachers, 2);
    assert_eq!(summary.proctors, 1);
    assert_eq!(summary.classes, 1);
    assert_eq!(summary.subjects, 4);
    assert_eq!(summary.students, 3);
    assert_eq!(summary.rooms, 4, "Draf+Aktif+Ditutup guru 1, Draf guru 2");
    assert_eq!(summary.questions, 20);

    let err = seed::run(app.pool(), &deps(&app), Profile::Test)
        .await
        .unwrap_err();
    assert!(err.to_string().contains("--reset"));

    let cookie = app.login("superadmin", DEV_PASSWORD).await;
    let res = app
        .send(TestRequest::get("/api/v1/admin/summary").session(&cookie))
        .await;
    assert_eq!(res.status, StatusCode::OK);
    let body = res.json.unwrap();
    assert_eq!(body["teachers_active"], 2);
    assert_eq!(body["students_active"], 3);
    assert_eq!(body["active_proctors"], 1);
    assert_eq!(body["checklist"]["classes_without_assignment"], 0);
    let guru = app.login("guru.mtk", DEV_PASSWORD).await;
    app.login("siswa.7a.01", DEV_PASSWORD).await;
    let pengawas = app.login("pengawas.01", DEV_PASSWORD).await;
    let res = app
        .send(TestRequest::get("/api/v1/me").session(&pengawas))
        .await;
    assert_eq!(res.json.unwrap()["role"], "proctor");

    // S3: the teacher sees exactly their own seeded draft room with questions.
    let res = app
        .send(TestRequest::get("/api/v1/teacher/rooms").session(&guru))
        .await;
    assert_eq!(res.status, StatusCode::OK);
    let rooms = res.json.unwrap();
    assert_eq!(rooms["meta"]["total"], 3);
    let draft = rooms["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["status"] == "draft")
        .expect("room Draf");
    assert_eq!(draft["question_count"], 5);
    let room_id = draft["id"].as_str().unwrap().to_owned();
    let res = app
        .send(
            TestRequest::get(&format!("/api/v1/teacher/rooms/{room_id}/questions")).session(&guru),
        )
        .await;
    let qs = res.json.unwrap();
    assert_eq!(qs["items"].as_array().unwrap().len(), 5);
    assert!(
        qs["items"][1]["image_url"].as_str().is_some(),
        "soal kedua matematika bergambar"
    );

    seed::reset(app.pool()).await.unwrap();
    let summary = seed::run(app.pool(), &deps(&app), Profile::Demo)
        .await
        .unwrap();
    assert_eq!(summary.students, 90);
    assert_eq!(summary.proctors, 2);
    assert_eq!(summary.classes, 3);
    assert_eq!(summary.rooms, 12, "Draf + Aktif + Ditutup per mapel");
    assert_eq!(summary.questions, 120);
    assert!(
        summary.attempts > 4 * 70,
        "±80 attempt per room Ditutup + 1 berjalan: {}",
        summary.attempts
    );
    // S7: every submit reason is represented, scores vary, some students
    // never started (Tidak mengerjakan), and page_closed is recorded only.
    let reasons: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT submit_reason::text FROM attempts WHERE submitted_at IS NOT NULL ORDER BY 1",
    )
    .fetch_all(app.pool())
    .await
    .unwrap();
    assert_eq!(
        reasons,
        ["focus_violation", "manual", "room_closed", "time_up"]
    );
    let (min, max): (i32, i32) =
        sqlx::query_as("SELECT min(score), max(score) FROM attempts WHERE score IS NOT NULL")
            .fetch_one(app.pool())
            .await
            .unwrap();
    assert!(min < 50 && max >= 90, "nilai tersebar: {min}..{max}");
    let not_taken: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM rooms r JOIN users u ON u.role = 'student'
         WHERE r.status = 'closed'
           AND NOT EXISTS (SELECT 1 FROM attempts a WHERE a.room_id = r.id AND a.student_id = u.id)",
    )
    .fetch_one(app.pool())
    .await
    .unwrap();
    assert!(not_taken > 0, "ada siswa Tidak mengerjakan");
    let focus: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM attempts WHERE submit_reason = 'focus_violation' AND violation_count = 2",
    )
    .fetch_one(app.pool())
    .await
    .unwrap();
    assert!(focus > 0);
    let page_closed: i64 =
        sqlx::query_scalar("SELECT count(*) FROM focus_violations WHERE kind = 'page_closed'")
            .fetch_one(app.pool())
            .await
            .unwrap();
    assert!(page_closed > 0, "catatan page_closed untuk rekap guru");
    let running: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM attempts a JOIN rooms r ON r.id = a.room_id
         WHERE a.submitted_at IS NULL AND r.status = 'active'",
    )
    .fetch_one(app.pool())
    .await
    .unwrap();
    assert_eq!(running, 1, "satu attempt berjalan untuk demo tutup room");
    // The history endpoint shows the three statuses for a seeded student.
    let siswa = app.login("siswa.7a.01", DEV_PASSWORD).await;
    let res = app
        .send(TestRequest::get("/api/v1/student/history").session(&siswa))
        .await;
    assert_eq!(res.status, StatusCode::OK);
    let items = res.json.unwrap()["items"].as_array().unwrap().clone();
    assert_eq!(items.len(), 4, "satu baris per room Ditutup");
    assert!(items.iter().all(|i| {
        let st = i["result"]["status"].as_str().unwrap();
        st == "score_available" || st == "not_taken"
    }));
    let branding = app.send(TestRequest::get("/api/v1/public/branding")).await;
    assert_eq!(branding.str("primary_color"), "#1f5c4a");
}
