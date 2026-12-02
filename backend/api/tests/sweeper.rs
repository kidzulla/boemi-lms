//! S6: the auto-submit sweeper (`docs/TRD.md` 6.6, 8; ADR-03). Attempts past
//! `deadline_at` (+ grace) end with `time_up` through `finalize_attempt`,
//! locked rows are skipped (`SKIP LOCKED`), and the worker loop drives it.

use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use axum::http::StatusCode;
use boemi_api::services::attempts::{SweepReport, sweep_due};
use boemi_domain::auth::Role;
use boemi_test_support::{TestApp, TestRequest, UserBuilder, teacher_with_assignment};
use serde_json::{Value, json};
use sqlx::{Connection, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

static NISN_SEQ: AtomicU64 = AtomicU64::new(7000);

/// Active room with two single-key questions; returns `(room_id, code)`.
async fn active_room(app: &TestApp) -> (String, String) {
    let teacher = teacher_with_assignment(app, "guru.sweep").await;
    let res = app
        .send(
            TestRequest::post("/api/v1/teacher/rooms")
                .session(&teacher.cookie)
                .json(json!({
                    "title": "UH Sweeper",
                    "subject_id": teacher.subject_id,
                    "duration_minutes": 30,
                })),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    let room = res.json.unwrap();
    let id = room["id"].as_str().unwrap().to_owned();
    for i in 0..2 {
        let res = app
            .send(
                TestRequest::post(&format!("/api/v1/teacher/rooms/{id}/questions"))
                    .session(&teacher.cookie)
                    .json(json!({
                        "body": format!("Soal {}", i + 1),
                        "options": [
                            { "body": "A", "is_correct": true },
                            { "body": "B", "is_correct": false },
                        ]
                    })),
            )
            .await;
        assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    }
    let res = app
        .send(
            TestRequest::post(&format!("/api/v1/teacher/rooms/{id}/activate"))
                .session(&teacher.cookie),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    (id, room["code"].as_str().unwrap().to_owned())
}

/// Starts an attempt for a fresh student and answers the first question
/// correctly; returns the attempt id.
async fn started_attempt(app: &TestApp, code: &str, username: &str) -> String {
    UserBuilder::new(Role::Student)
        .username(username)
        .nisn(&format!("{:010}", NISN_SEQ.fetch_add(1, Ordering::Relaxed)))
        .insert(app)
        .await;
    let cookie = app
        .login(username, boemi_test_support::DEFAULT_PASSWORD)
        .await;
    let res = app
        .send(TestRequest::post(&format!("/api/v1/student/rooms/{code}/attempt")).session(&cookie))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let body: Value = res.json.unwrap();
    let id = body["attempt_id"].as_str().unwrap().to_owned();
    let session = body["session_id"].as_str().unwrap();
    let q = &body["questions"][0];
    let qid = q["id"].as_str().unwrap();
    let key = q["options"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["body"] == "A")
        .unwrap()["id"]
        .as_str()
        .unwrap();
    let res = app
        .send(
            TestRequest::put(&format!("/api/v1/student/attempts/{id}/answers/{qid}"))
                .session(&cookie)
                .header("x-attempt-session", session)
                .json(json!({ "option_id": key, "client_seq": 1 })),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    id
}

async fn backdate_deadline(pool: &PgPool, attempt_id: &str, seconds: i64) {
    sqlx::query(
        "UPDATE attempts SET deadline_at = now() - make_interval(secs => $2) WHERE id = $1",
    )
    .bind(attempt_id.parse::<Uuid>().unwrap())
    .bind(seconds as f64)
    .execute(pool)
    .await
    .unwrap();
}

async fn row(pool: &PgPool, attempt_id: &str) -> (Option<String>, Option<i32>) {
    sqlx::query_as::<_, (Option<String>, Option<i32>)>(
        "SELECT submit_reason::text, score FROM attempts WHERE id = $1",
    )
    .bind(attempt_id.parse::<Uuid>().unwrap())
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn audit_count(pool: &PgPool, action: &str) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM audit_logs WHERE action = $1")
        .bind(action)
        .fetch_one(pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn sweep_finalizes_overdue_attempts_with_time_up_only() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let (_, code) = active_room(&app).await;
    let overdue = started_attempt(&app, &code, "siswa.lewat").await;
    let within_grace = started_attempt(&app, &code, "siswa.toleransi").await;
    let running = started_attempt(&app, &code, "siswa.jalan").await;
    backdate_deadline(app.pool(), &overdue, 10).await;
    backdate_deadline(app.pool(), &within_grace, 1).await;

    let now = OffsetDateTime::now_utc();
    let report = sweep_due(app.pool(), now, 3).await.unwrap();
    assert_eq!(report.finalized, 1, "{report:?}");
    let lateness = report.max_lateness.expect("ada keterlambatan");
    assert!(lateness >= time::Duration::seconds(9) && lateness < time::Duration::seconds(60));

    assert_eq!(
        row(app.pool(), &overdue).await,
        (Some("time_up".to_owned()), Some(50)),
        "1 benar dari 2"
    );
    assert_eq!(
        row(app.pool(), &within_grace).await,
        (None, None),
        "masih dalam toleransi"
    );
    assert_eq!(row(app.pool(), &running).await, (None, None));
    assert_eq!(audit_count(app.pool(), "attempt.submitted").await, 1);

    // Idempotent: a second sweep finds nothing new.
    let again = sweep_due(app.pool(), OffsetDateTime::now_utc(), 3)
        .await
        .unwrap();
    assert_eq!(again, SweepReport::default());
    assert_eq!(audit_count(app.pool(), "attempt.submitted").await, 1);
}

#[tokio::test]
async fn sweep_skips_rows_locked_by_another_transaction() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let (_, code) = active_room(&app).await;
    let id = started_attempt(&app, &code, "siswa.terkunci").await;
    backdate_deadline(app.pool(), &id, 10).await;

    // Another connection (e.g. a student request) holds the row.
    let mut other = sqlx::PgConnection::connect(&app.config().database_url)
        .await
        .unwrap();
    let mut tx = other.begin().await.unwrap();
    sqlx::query("SELECT id FROM attempts WHERE id = $1 FOR UPDATE")
        .bind(id.parse::<Uuid>().unwrap())
        .fetch_one(&mut *tx)
        .await
        .unwrap();

    let blocked = tokio::time::timeout(
        Duration::from_secs(5),
        sweep_due(app.pool(), OffsetDateTime::now_utc(), 3),
    )
    .await
    .expect("sweep tidak boleh menunggu baris terkunci")
    .unwrap();
    assert_eq!(blocked.finalized, 0, "SKIP LOCKED");
    assert_eq!(row(app.pool(), &id).await, (None, None));

    tx.rollback().await.unwrap();
    let after = sweep_due(app.pool(), OffsetDateTime::now_utc(), 3)
        .await
        .unwrap();
    assert_eq!(after.finalized, 1);
    assert_eq!(row(app.pool(), &id).await.0.as_deref(), Some("time_up"));
}

#[tokio::test]
async fn worker_loop_auto_submits_within_seconds() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let (_, code) = active_room(&app).await;
    let id = started_attempt(&app, &code, "siswa.worker").await;
    backdate_deadline(app.pool(), &id, 10).await;

    let pool = app.pool().clone();
    let runs = Arc::new(AtomicU64::new(0));
    let counter = runs.clone();
    let job: boemi_worker::SweepJob = Arc::new(move || {
        let pool = pool.clone();
        let counter = counter.clone();
        Box::pin(async move {
            counter.fetch_add(1, Ordering::SeqCst);
            let report = sweep_due(&pool, OffsetDateTime::now_utc(), 3)
                .await
                .map_err(|e| -> boemi_worker::JobError { e.message.into() })?;
            Ok(report.finalized)
        })
    });
    let worker = boemi_worker::spawn(Duration::from_millis(200), job);

    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    loop {
        if row(app.pool(), &id).await.0.is_some() {
            break;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "sweeper tidak memfinalisasi dalam 5 detik"
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    worker.shutdown().await;
    assert!(runs.load(Ordering::SeqCst) >= 1);
    assert_eq!(
        row(app.pool(), &id).await,
        (Some("time_up".to_owned()), Some(50))
    );
    assert_eq!(audit_count(app.pool(), "attempt.submitted").await, 1);
}
