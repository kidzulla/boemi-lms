//! S11: `/monitor/rooms/{code}` and `/monitor/snapshot` (ADR-15, FR-55–FR-58,
//! FR-64, `docs/TRD.md` 5 "Aturan endpoint pemantauan"): role matrix, the
//! identical `ROOM_UNAVAILABLE`, active/closed/unavailable rooms, participant
//! status and "Perlu ditegur", row order, leak test (no score, correct count,
//! NISN, key, or answers), audit dedup, and the 20/minute rate limit.

use std::sync::atomic::{AtomicU64, Ordering};

use axum::http::{Method, StatusCode};
use boemi_domain::auth::Role;
use boemi_test_support::{
    DEFAULT_PASSWORD, TeacherFixture, TestApp, TestRequest, TestResponse, UserBuilder,
    assert_role_matrix, teacher_with_assignment,
};
use serde_json::{Value, json};
use uuid::Uuid;

static NISN_SEQ: AtomicU64 = AtomicU64::new(7_100_000_000);

struct Room {
    id: String,
    code: String,
}

async fn room(app: &TestApp, t: &TeacherFixture, title: &str, activate: bool) -> Room {
    let res = app
        .send(
            TestRequest::post("/api/v1/teacher/rooms")
                .session(&t.cookie)
                .json(json!({
                    "title": title,
                    "subject_id": t.subject_id,
                    "target_class_ids": [t.class_id],
                    "duration_minutes": 30,
                })),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    let body = res.json.unwrap();
    let id = body["id"].as_str().unwrap().to_owned();
    let code = body["code"].as_str().unwrap().to_owned();
    let res = app
        .send(
            TestRequest::post(&format!("/api/v1/teacher/rooms/{id}/questions"))
                .session(&t.cookie)
                .json(json!({
                    "body": "Soal 1",
                    "options": [
                        { "body": "A", "is_correct": true },
                        { "body": "B", "is_correct": false },
                    ]
                })),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    if activate {
        let res = app
            .send(
                TestRequest::post(&format!("/api/v1/teacher/rooms/{id}/activate"))
                    .session(&t.cookie),
            )
            .await;
        assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    }
    Room { id, code }
}

async fn student(app: &TestApp, username: &str, full_name: &str, class_id: Uuid) -> String {
    UserBuilder::new(Role::Student)
        .username(username)
        .full_name(full_name)
        .nisn(&format!("{:010}", NISN_SEQ.fetch_add(1, Ordering::Relaxed)))
        .class_id(class_id)
        .insert(app)
        .await;
    app.login(username, DEFAULT_PASSWORD).await
}

/// Starts an attempt; returns `(attempt_id, session_id)`.
async fn start(app: &TestApp, cookie: &str, code: &str) -> (String, String) {
    let res = app
        .send(TestRequest::post(&format!("/api/v1/student/rooms/{code}/attempt")).session(cookie))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let body = res.json.unwrap();
    (
        body["attempt_id"].as_str().unwrap().to_owned(),
        body["session_id"].as_str().unwrap().to_owned(),
    )
}

async fn violation(app: &TestApp, cookie: &str, attempt: &str, session: &str, kind: &str) {
    let res = app
        .send(
            TestRequest::post(&format!("/api/v1/student/attempts/{attempt}/violations"))
                .session(cookie)
                .header("x-attempt-session", session)
                .json(json!({ "kind": kind, "duration_ms": 3000 })),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
}

async fn submit(app: &TestApp, cookie: &str, attempt: &str, session: &str) {
    let res = app
        .send(
            TestRequest::post(&format!("/api/v1/student/attempts/{attempt}/submit"))
                .session(cookie)
                .header("x-attempt-session", session),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
}

async fn proctor(app: &TestApp, username: &str) -> String {
    UserBuilder::new(Role::Proctor)
        .username(username)
        .insert(app)
        .await;
    app.login(username, DEFAULT_PASSWORD).await
}

async fn get(app: &TestApp, cookie: &str, path: &str) -> TestResponse {
    app.send(TestRequest::get(&format!("/api/v1{path}")).session(cookie))
        .await
}

async fn snapshot(app: &TestApp, cookie: &str, codes: &str) -> Value {
    let res = get(app, cookie, &format!("/monitor/snapshot?codes={codes}")).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    res.json.unwrap()
}

fn item<'a>(snap: &'a Value, name: &str) -> &'a Value {
    snap["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["full_name"] == name)
        .unwrap_or_else(|| panic!("{name} tidak ada di snapshot: {snap}"))
}

/// Every object key anywhere in `value`.
fn keys(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (k, v) in map {
                out.push(k.clone());
                keys(v, out);
            }
        }
        Value::Array(items) => items.iter().for_each(|v| keys(v, out)),
        _ => {}
    }
}

/// FR-57 / `docs/TRD.md` 9: monitoring responses never carry a score,
/// correct count, NISN, answer key, or answers.
fn assert_no_leak(body: &Value) {
    let mut all = Vec::new();
    keys(body, &mut all);
    for forbidden in [
        "score",
        "correct_count",
        "nisn",
        "is_correct",
        "answers",
        "option_id",
        "average_score",
        "options",
        "body",
    ] {
        assert!(
            !all.iter().any(|k| k == forbidden),
            "kunci `{forbidden}` bocor di respons pemantauan: {body}"
        );
    }
    let text = body.to_string();
    assert!(
        !text.contains("71000000"),
        "NISN seed tes muncul di respons: {text}"
    );
}

#[tokio::test]
async fn monitor_endpoints_allow_proctor_and_teacher_only() {
    // No setup wizard: the role matrix inserts its own super admin (ADR-11
    // allows only one).
    let app = TestApp::spawn().await;
    let t = teacher_with_assignment(&app, "guru.matrix").await;
    let r = room(&app, &t, "UH Matriks", true).await;
    let router = app.router();
    for path in [
        format!("/api/v1/monitor/rooms/{}", r.code),
        format!("/api/v1/monitor/snapshot?codes={}", r.code),
    ] {
        assert_role_matrix(
            &app,
            router.clone(),
            Method::GET,
            &path,
            None,
            &[Role::Proctor, Role::Teacher],
        )
        .await;
    }
}

#[tokio::test]
async fn add_room_only_for_active_rooms_with_identical_unavailable() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let t = teacher_with_assignment(&app, "guru.tambah").await;
    let active = room(&app, &t, "UH 1: Pecahan", true).await;
    let draft = room(&app, &t, "UH Draf", false).await;
    let closed = room(&app, &t, "UH Ditutup", true).await;
    let res = app
        .send(
            TestRequest::post(&format!("/api/v1/teacher/rooms/{}/close", closed.id))
                .session(&t.cookie),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let p = proctor(&app, "pengawas.tambah").await;

    let res = get(
        &app,
        &p,
        &format!("/monitor/rooms/{}", active.code.to_lowercase()),
    )
    .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let body = res.json.clone().unwrap();
    assert_eq!(body["code"], active.code.as_str());
    assert_eq!(body["title"], "UH 1: Pecahan");
    assert_eq!(body["subject_name"], "Mapel guru.tambah");
    assert_eq!(body["status"], "active");
    assert_eq!(body["own"], false);
    assert_eq!(body["target_classes"][0]["name"], "K-guru.tambah");
    assert_no_leak(&body);

    // The owning teacher sees `own = true` (S12 badge "Room milikmu").
    let res = get(&app, &t.cookie, &format!("/monitor/rooms/{}", active.code)).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.json.unwrap()["own"], true);

    let reference = get(&app, &p, "/monitor/rooms/ZZZZZZ").await;
    assert_eq!(reference.status, StatusCode::NOT_FOUND);
    assert_eq!(reference.code(), Some("ROOM_UNAVAILABLE"));
    for code in [draft.code.as_str(), closed.code.as_str(), "abc", "O0IL1Q"] {
        let res = get(&app, &p, &format!("/monitor/rooms/{code}")).await;
        assert_eq!(res.status, StatusCode::NOT_FOUND, "{code}");
        assert_eq!(res.json, reference.json, "jawaban {code} harus identik");
    }
}

#[tokio::test]
async fn snapshot_merges_rooms_with_status_attention_and_order() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let a = teacher_with_assignment(&app, "guru.8a").await;
    let b = teacher_with_assignment(&app, "guru.8b").await;
    let ra = room(&app, &a, "UH IPA", true).await;
    let rb = room(&app, &b, "UH IPS", true).await;

    let ani = student(&app, "ani", "Ani", a.class_id).await;
    let budi = student(&app, "budi", "Budi", a.class_id).await;
    let citra = student(&app, "citra", "Citra", a.class_id).await;
    let _dodi = student(&app, "dodi", "Dodi", b.class_id).await;
    let eka = student(&app, "eka", "Eka", b.class_id).await;

    let (ani_attempt, ani_session) = start(&app, &ani, &ra.code).await;
    violation(&app, &ani, &ani_attempt, &ani_session, "tab_hidden").await;
    violation(&app, &ani, &ani_attempt, &ani_session, "page_closed").await;
    start(&app, &budi, &ra.code).await;
    let (citra_attempt, citra_session) = start(&app, &citra, &ra.code).await;
    submit(&app, &citra, &citra_attempt, &citra_session).await;
    // Eka is in room B's class but takes room A too (ADR-06: no class gate).
    start(&app, &eka, &ra.code).await;

    let p = proctor(&app, "pengawas.snap").await;
    let codes = format!("{},{},ZZZZZZ,{}", ra.code, rb.code.to_lowercase(), ra.code);
    let snap = snapshot(&app, &p, &codes).await;
    assert_no_leak(&snap);

    let rooms = snap["rooms"].as_array().unwrap();
    assert_eq!(rooms.len(), 3, "duplikat dibuang: {snap}");
    assert_eq!(rooms[0]["code"], ra.code.as_str());
    assert_eq!(rooms[0]["status"], "active");
    assert_eq!(rooms[0]["title"], "UH IPA");
    assert_eq!(rooms[0]["entered_count"], 4);
    assert_eq!(rooms[1]["code"], rb.code.as_str());
    assert_eq!(rooms[1]["entered_count"], 0);
    assert_eq!(rooms[2]["code"], "ZZZZZZ");
    assert_eq!(rooms[2]["status"], "unavailable");
    assert!(rooms[2]["title"].is_null());

    let ani_row = item(&snap, "Ani");
    assert_eq!(ani_row["status"], "in_progress");
    assert_eq!(ani_row["needs_attention"], true);
    assert_eq!(ani_row["violation_count"], 1);
    assert_eq!(ani_row["last_violation_kind"], "tab_hidden");
    assert!(ani_row["last_violation_at"].is_string());
    assert_eq!(ani_row["page_closed_count"], 1);
    assert_eq!(ani_row["room_code"], ra.code.as_str());
    assert_eq!(ani_row["class_name"], "K-guru.8a");
    assert!(ani_row["deadline_at"].is_string());

    assert_eq!(item(&snap, "Budi")["needs_attention"], false);
    assert_eq!(item(&snap, "Citra")["status"], "submitted");
    assert_eq!(item(&snap, "Citra")["submit_reason"], "manual");
    assert_eq!(item(&snap, "Eka")["class_name"], "K-guru.8b");
    assert_eq!(item(&snap, "Eka")["room_code"], ra.code.as_str());

    // Dodi is in room B's target class and has not started.
    let dodi = snap["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["full_name"] == "Dodi" && i["room_code"] == rb.code.as_str())
        .unwrap();
    assert_eq!(dodi["status"], "not_started");
    assert!(dodi["deadline_at"].is_null());

    // Order (6.11): Perlu ditegur → in progress → not started → submitted.
    let order: Vec<&str> = snap["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["status"].as_str().unwrap())
        .collect();
    assert_eq!(snap["items"][0]["full_name"], "Ani");
    let rank = |s: &str| match s {
        "in_progress" => 1,
        "not_started" => 2,
        "submitted" => 3,
        _ => 4,
    };
    assert!(
        order.windows(2).all(|w| rank(w[0]) <= rank(w[1])),
        "urutan salah: {order:?}"
    );
}

#[tokio::test]
async fn closed_room_keeps_last_data_then_becomes_unavailable() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let t = teacher_with_assignment(&app, "guru.tutup").await;
    let r = room(&app, &t, "UH Tutup", true).await;
    let draft = room(&app, &t, "UH Draf", false).await;
    let ani = student(&app, "ani.tutup", "Ani", t.class_id).await;
    let _budi = student(&app, "budi.tutup", "Budi", t.class_id).await;
    let (attempt, session) = start(&app, &ani, &r.code).await;
    violation(&app, &ani, &attempt, &session, "window_blur").await;
    let p = proctor(&app, "pengawas.tutup").await;

    let res = app
        .send(
            TestRequest::post(&format!("/api/v1/teacher/rooms/{}/close", r.id)).session(&t.cookie),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);

    let snap = snapshot(&app, &p, &format!("{},{}", r.code, draft.code)).await;
    assert_no_leak(&snap);
    assert_eq!(snap["rooms"][0]["status"], "closed");
    assert!(snap["rooms"][0]["closed_at"].is_string());
    assert_eq!(snap["rooms"][0]["title"], "UH Tutup");
    assert_eq!(snap["rooms"][1]["status"], "unavailable");
    assert!(snap["rooms"][1]["title"].is_null());
    let ani_row = item(&snap, "Ani");
    assert_eq!(ani_row["status"], "submitted");
    assert_eq!(ani_row["submit_reason"], "room_closed");
    assert_eq!(ani_row["needs_attention"], false);
    assert_eq!(item(&snap, "Budi")["status"], "not_taken");

    // Closed more than 24 hours ago → unavailable, no participants.
    sqlx::query("UPDATE rooms SET closed_at = now() - interval '25 hours' WHERE code = $1")
        .bind(&r.code)
        .execute(app.pool())
        .await
        .unwrap();
    let snap = snapshot(&app, &p, &r.code).await;
    assert_eq!(snap["rooms"][0]["status"], "unavailable");
    assert!(snap["items"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn snapshot_rejects_more_than_ten_codes() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let p = proctor(&app, "pengawas.batas").await;
    let ten = "AAAAAA,BBBBBB,CCCCCC,DDDDDD,EEEEEE,FFFFFF,GGGGGG,HHHHHH,JJJJJJ,KKKKKK";
    let snap = snapshot(&app, &p, ten).await;
    assert_eq!(snap["rooms"].as_array().unwrap().len(), 10);
    let res = get(&app, &p, &format!("/monitor/snapshot?codes={ten},MMMMMM")).await;
    assert_eq!(
        res.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "{:?}",
        res.json
    );
    assert_eq!(res.code(), Some("VALIDATION_ERROR"));
    assert!(res.field_message("codes").is_some(), "{:?}", res.json);
    // No codes: an empty snapshot, not an error.
    let snap = snapshot(&app, &p, "").await;
    assert!(snap["rooms"].as_array().unwrap().is_empty());
}

/// S12 (FR-57, FR-63): a teacher in monitor mode gets the same score-free
/// view for another teacher's room and for their own room, before and after
/// the room is closed (when scores exist).
#[tokio::test]
async fn teacher_monitor_mode_never_gets_scores_or_nisn() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let owner = teacher_with_assignment(&app, "guru.pemilik").await;
    let other = teacher_with_assignment(&app, "guru.lain").await;
    let mine = room(&app, &owner, "UH Milik Sendiri", true).await;
    let theirs = room(&app, &other, "UH Guru Lain", true).await;
    let ani = student(&app, "ani.s12", "Ani", owner.class_id).await;
    let budi = student(&app, "budi.s12", "Budi", other.class_id).await;
    let (a1, s1) = start(&app, &ani, &mine.code).await;
    submit(&app, &ani, &a1, &s1).await;
    let (a2, s2) = start(&app, &budi, &theirs.code).await;
    submit(&app, &budi, &a2, &s2).await;

    // Adding a room: `own` only for the owner's room.
    for (code, own) in [(&mine.code, true), (&theirs.code, false)] {
        let res = get(&app, &owner.cookie, &format!("/monitor/rooms/{code}")).await;
        assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
        let body = res.json.unwrap();
        assert_eq!(body["own"], own, "{code}");
        assert_no_leak(&body);
    }
    let codes = format!("{},{}", mine.code, theirs.code);
    let snap = snapshot(&app, &owner.cookie, &codes).await;
    assert_no_leak(&snap);
    assert_eq!(item(&snap, "Ani")["status"], "submitted");
    assert_eq!(item(&snap, "Budi")["status"], "submitted");

    // After closing, scores exist (the owner's results page shows them), yet
    // the monitor view for both teachers stays score-free.
    for (t, r) in [(&owner, &mine), (&other, &theirs)] {
        let res = app
            .send(
                TestRequest::post(&format!("/api/v1/teacher/rooms/{}/close", r.id))
                    .session(&t.cookie),
            )
            .await;
        assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    }
    let results = get(
        &app,
        &owner.cookie,
        &format!("/teacher/rooms/{}/results", mine.id),
    )
    .await;
    assert_eq!(results.status, StatusCode::OK, "{:?}", results.json);
    assert!(results.json.unwrap().to_string().contains("score"));
    for cookie in [&owner.cookie, &other.cookie] {
        let snap = snapshot(&app, cookie, &codes).await;
        assert_no_leak(&snap);
        assert_eq!(snap["rooms"][0]["status"], "closed");
        assert_eq!(snap["rooms"][1]["status"], "closed");
        assert_eq!(item(&snap, "Ani")["status"], "submitted");
    }
    // A closed room can no longer be added, even by its owner.
    let res = get(
        &app,
        &owner.cookie,
        &format!("/monitor/rooms/{}", mine.code),
    )
    .await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
    assert_eq!(res.code(), Some("ROOM_UNAVAILABLE"));
}

#[tokio::test]
async fn teacher_monitor_audit_records_teacher_role() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let owner = teacher_with_assignment(&app, "guru.audit.pemilik").await;
    let watcher = teacher_with_assignment(&app, "guru.audit.pengawas").await;
    let r = room(&app, &owner, "UH Audit Guru", true).await;
    let res = get(&app, &watcher.cookie, &format!("/monitor/rooms/{}", r.code)).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let rows = audit_rows(&app, watcher.teacher_id).await;
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0]["role"], "teacher");
    assert_eq!(rows[0]["room_code"], r.code.as_str());
}

async fn audit_rows(app: &TestApp, actor: Uuid) -> Vec<Value> {
    sqlx::query_scalar::<_, Value>(
        "SELECT payload FROM audit_logs WHERE action = 'room.monitor_opened' AND actor_id = $1",
    )
    .bind(actor)
    .fetch_all(app.pool())
    .await
    .unwrap()
}

#[tokio::test]
async fn monitor_opened_audit_is_deduplicated_per_user_and_room() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let t = teacher_with_assignment(&app, "guru.audit").await;
    let r1 = room(&app, &t, "UH A", true).await;
    let r2 = room(&app, &t, "UH B", true).await;
    let p1 = UserBuilder::new(Role::Proctor)
        .username("pengawas.a1")
        .insert(&app)
        .await;
    let p2 = UserBuilder::new(Role::Proctor)
        .username("pengawas.a2")
        .insert(&app)
        .await;
    let c1 = app.login("pengawas.a1", DEFAULT_PASSWORD).await;
    let c2 = app.login("pengawas.a2", DEFAULT_PASSWORD).await;

    for _ in 0..3 {
        let res = get(&app, &c1, &format!("/monitor/rooms/{}", r1.code)).await;
        assert_eq!(res.status, StatusCode::OK);
    }
    get(&app, &c1, &format!("/monitor/rooms/{}", r2.code)).await;
    get(&app, &c2, &format!("/monitor/rooms/{}", r1.code)).await;
    // Snapshots never write audit rows.
    snapshot(&app, &c1, &r1.code).await;

    let rows = audit_rows(&app, p1.id).await;
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert!(
        rows.iter()
            .any(|p| p["room_code"] == r1.code.as_str() && p["role"] == "proctor")
    );
    assert_eq!(audit_rows(&app, p2.id).await.len(), 1);
}

#[tokio::test]
async fn room_lookup_is_rate_limited_per_user() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let p = proctor(&app, "pengawas.cepat").await;
    let other = proctor(&app, "pengawas.lain").await;
    for i in 0..20 {
        let res = get(&app, &p, "/monitor/rooms/ZZZZZZ").await;
        assert_eq!(res.status, StatusCode::NOT_FOUND, "permintaan ke-{}", i + 1);
    }
    let res = get(&app, &p, "/monitor/rooms/ZZZZZZ").await;
    assert_eq!(res.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(res.code(), Some("RATE_LIMITED"));
    // Another user has their own budget; snapshots are not limited by it.
    assert_eq!(
        get(&app, &other, "/monitor/rooms/ZZZZZZ").await.status,
        StatusCode::NOT_FOUND
    );
    snapshot(&app, &p, "ZZZZZZ").await;
}
