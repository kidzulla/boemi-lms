//! S13: `GET /monitor/events?codes=` and the `RoomEventHub` (ADR-16,
//! FR-59, `docs/TRD.md` 6.11): role matrix, snapshot first, one
//! `participant` event per trigger and none for autosave, `room_closed`,
//! sweeper events, rolled-back transactions publish nothing, subscribing
//! before the snapshot loses no event, `Lagged` → fresh snapshot, logout or
//! a deactivated account ends the stream, `MONITOR_MAX_STREAMS` → `429`, no
//! compression on the stream, and the leak test on every frame (FR-57).

use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use axum::{
    Router,
    body::Body,
    http::{StatusCode, header},
    response::Response,
};
use boemi_api::{
    AppState, build_router,
    monitor_hub::MonitorEvent,
    routes::monitor::MonitorRoomClosedEvent,
    services::attempts::{close_room, finalize_attempt, sweep_due_and_publish},
};
use boemi_domain::{auth::Role, grading::SubmitReason};
use boemi_test_support::{
    DEFAULT_PASSWORD, TeacherFixture, TestApp, TestRequest, UserBuilder, teacher_with_assignment,
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use time::OffsetDateTime;
use uuid::Uuid;

static NISN_SEQ: AtomicU64 = AtomicU64::new(7_200_000_000);

/// How long a test waits for a frame that must come.
const FRAME_WAIT: Duration = Duration::from_secs(5);
/// How long a test waits to be sure that no frame comes.
const QUIET_WAIT: Duration = Duration::from_millis(400);

// ---------- fixtures ----------

struct Room {
    id: Uuid,
    code: String,
}

async fn room(app: &TestApp, t: &TeacherFixture, title: &str) -> Room {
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
    let id: Uuid = body["id"].as_str().unwrap().parse().unwrap();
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
    let res = app
        .send(TestRequest::post(&format!("/api/v1/teacher/rooms/{id}/activate")).session(&t.cookie))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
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

struct Attempt {
    id: String,
    session: String,
    first_question: String,
    first_option: String,
}

async fn start(app: &TestApp, cookie: &str, code: &str) -> Attempt {
    let res = app
        .send(TestRequest::post(&format!("/api/v1/student/rooms/{code}/attempt")).session(cookie))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let body = res.json.unwrap();
    Attempt {
        id: body["attempt_id"].as_str().unwrap().to_owned(),
        session: body["session_id"].as_str().unwrap().to_owned(),
        first_question: body["questions"][0]["id"].as_str().unwrap().to_owned(),
        first_option: body["questions"][0]["options"][0]["id"]
            .as_str()
            .unwrap()
            .to_owned(),
    }
}

async fn violation(app: &TestApp, cookie: &str, a: &Attempt, kind: &str) -> StatusCode {
    app.send(
        TestRequest::post(&format!("/api/v1/student/attempts/{}/violations", a.id))
            .session(cookie)
            .header("x-attempt-session", &a.session)
            .json(json!({ "kind": kind, "duration_ms": 3000 })),
    )
    .await
    .status
}

async fn proctor(app: &TestApp, username: &str) -> (Uuid, String) {
    let user = UserBuilder::new(Role::Proctor)
        .username(username)
        .insert(app)
        .await;
    (user.id, app.login(username, DEFAULT_PASSWORD).await)
}

// ---------- SSE client ----------

#[derive(Debug, Clone)]
struct Frame {
    /// `event:` name; `comment` for `: …` lines.
    event: String,
    data: Value,
}

/// Reads `text/event-stream` frames from a response body.
struct Sse {
    body: Body,
    buf: String,
}

impl Sse {
    fn new(res: Response) -> Self {
        assert_eq!(res.status(), StatusCode::OK);
        let content_type = res
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
            .to_owned();
        assert!(
            content_type.starts_with("text/event-stream"),
            "content-type {content_type}"
        );
        Self {
            body: res.into_body(),
            buf: String::new(),
        }
    }

    /// `None` when nothing came within `wait`; `Some(None)` when the stream
    /// ended; `Some(Some(frame))` otherwise.
    async fn next_within(&mut self, wait: Duration) -> Option<Option<Frame>> {
        loop {
            if let Some(end) = self.buf.find("\n\n") {
                let raw: String = self.buf.drain(..end + 2).collect();
                return Some(Some(parse_frame(&raw)));
            }
            let frame = match tokio::time::timeout(wait, self.body.frame()).await {
                Err(_) => return None,
                Ok(frame) => frame,
            };
            match frame {
                None => return Some(None),
                Some(Ok(frame)) => {
                    if let Ok(data) = frame.into_data() {
                        self.buf.push_str(&String::from_utf8_lossy(&data));
                    }
                }
                Some(Err(error)) => panic!("body error: {error}"),
            }
        }
    }

    /// The next frame that is not a heartbeat comment.
    async fn next(&mut self) -> Frame {
        loop {
            let frame = self
                .next_within(FRAME_WAIT)
                .await
                .expect("tidak ada frame SSE dalam 5 detik")
                .expect("stream SSE berakhir");
            if frame.event != "comment" {
                assert_no_leak(&frame.data);
                return frame;
            }
        }
    }

    /// Asserts that no event (heartbeats aside) arrives for a while.
    async fn assert_quiet(&mut self) {
        loop {
            match self.next_within(QUIET_WAIT).await {
                None => return,
                Some(Some(frame)) if frame.event == "comment" => {}
                Some(other) => panic!("tidak boleh ada event, dapat {other:?}"),
            }
        }
    }

    /// Waits for the end of the stream, skipping heartbeats.
    async fn assert_ends(&mut self) {
        loop {
            match self.next_within(FRAME_WAIT).await {
                Some(None) => return,
                Some(Some(frame)) if frame.event == "comment" => {}
                Some(Some(frame)) => panic!("stream harus berakhir, dapat {frame:?}"),
                None => panic!("stream masih terbuka"),
            }
        }
    }
}

fn parse_frame(raw: &str) -> Frame {
    let mut event = "message".to_owned();
    let mut data = String::new();
    let mut comment = false;
    for line in raw.lines() {
        if let Some(rest) = line.strip_prefix("event:") {
            event = rest.trim().to_owned();
        } else if let Some(rest) = line.strip_prefix("data:") {
            data.push_str(rest.trim_start());
        } else if line.starts_with(':') {
            comment = true;
        }
    }
    if comment && data.is_empty() {
        return Frame {
            event: "comment".to_owned(),
            data: Value::Null,
        };
    }
    Frame {
        event,
        data: serde_json::from_str(&data).unwrap_or(Value::Null),
    }
}

fn events_request(cookie: &str, codes: &str) -> TestRequest {
    TestRequest::get(&format!("/api/v1/monitor/events?codes={codes}")).session(cookie)
}

async fn open(app: &TestApp, router: Router, cookie: &str, codes: &str) -> Sse {
    Sse::new(app.open_via(router, events_request(cookie, codes)).await)
}

/// A router over a modified copy of the app state (short heartbeat, small
/// stream limit). It shares the pool, the hub, and the session cache.
fn router_with(app: &TestApp, edit: impl FnOnce(&mut AppState)) -> Router {
    let mut state = app.state().clone();
    edit(&mut state);
    build_router(state)
}

// ---------- leak test (FR-57) ----------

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
            "kunci `{forbidden}` bocor di stream pemantauan: {body}"
        );
    }
    assert!(
        !body.to_string().contains("72000000"),
        "NISN seed tes muncul di stream: {body}"
    );
}

// ---------- tests ----------

#[tokio::test]
async fn events_allow_proctor_and_teacher_only_and_validate_codes() {
    let app = TestApp::spawn().await;
    let t = teacher_with_assignment(&app, "guru.sse.matrix").await;
    let r = room(&app, &t, "UH Matriks SSE").await;
    let router = app.router();

    let anonymous = app
        .send_via(
            router.clone(),
            TestRequest::get(&format!("/api/v1/monitor/events?codes={}", r.code)),
        )
        .await;
    assert_eq!(anonymous.status, StatusCode::UNAUTHORIZED);

    for role in [Role::SuperAdmin, Role::Student] {
        let username = format!("sse_{}", role.as_str());
        let mut builder = UserBuilder::new(role).username(&username);
        if role == Role::Student {
            builder = builder.class_id(t.class_id).nisn("7299999999");
        }
        builder.insert(&app).await;
        let cookie = app.login(&username, DEFAULT_PASSWORD).await;
        let res = app
            .send_via(router.clone(), events_request(&cookie, &r.code))
            .await;
        assert_eq!(res.status, StatusCode::FORBIDDEN, "{role:?}");
        assert_eq!(res.code(), Some("FORBIDDEN"));
    }

    let (_, proctor_cookie) = proctor(&app, "pengawas.sse.matrix").await;
    for cookie in [&proctor_cookie, &t.cookie] {
        let mut sse = open(&app, router.clone(), cookie, &r.code).await;
        assert_eq!(sse.next().await.event, "snapshot");
    }

    let eleven = (0..11)
        .map(|i| format!("ZZZZZ{i}"))
        .collect::<Vec<_>>()
        .join(",");
    let res = app
        .send_via(router.clone(), events_request(&proctor_cookie, &eleven))
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.code(), Some("VALIDATION_ERROR"));
}

#[tokio::test]
async fn stream_is_never_compressed() {
    let app = TestApp::spawn().await;
    let t = teacher_with_assignment(&app, "guru.sse.gzip").await;
    let r = room(&app, &t, "UH Gzip").await;
    let (_, cookie) = proctor(&app, "pengawas.sse.gzip").await;
    let res = app
        .open_via(
            app.router(),
            events_request(&cookie, &r.code).header("accept-encoding", "gzip"),
        )
        .await;
    assert_eq!(res.status(), StatusCode::OK);
    assert!(res.headers().get(header::CONTENT_ENCODING).is_none());
    assert_eq!(
        res.headers()
            .get("x-accel-buffering")
            .and_then(|v| v.to_str().ok()),
        Some("no")
    );
    let mut sse = Sse::new(res);
    assert_eq!(sse.next().await.event, "snapshot");
}

#[tokio::test]
async fn snapshot_first_then_one_event_per_trigger_and_none_for_autosave() {
    let app = TestApp::spawn().await;
    let t = teacher_with_assignment(&app, "guru.sse.flow").await;
    let r = room(&app, &t, "UH Alur SSE").await;
    let other = room(&app, &t, "UH Tidak Diawasi").await;
    let ani = student(&app, "ani.sse", "Ani Lestari", t.class_id).await;
    let (_, cookie) = proctor(&app, "pengawas.sse.flow").await;
    let router = app.router();

    let mut sse = open(&app, router.clone(), &cookie, &r.code).await;
    let snap = sse.next().await;
    assert_eq!(snap.event, "snapshot");
    assert_eq!(snap.data["rooms"][0]["code"], r.code.as_str());
    assert_eq!(snap.data["items"][0]["status"], "not_started");

    // Started.
    let a = start(&app, &ani, &r.code).await;
    let ev = sse.next().await;
    assert_eq!(ev.event, "participant");
    assert_eq!(ev.data["cause"], "started");
    assert_eq!(ev.data["item"]["full_name"], "Ani Lestari");
    assert_eq!(ev.data["item"]["room_code"], r.code.as_str());
    assert_eq!(ev.data["item"]["status"], "in_progress");
    assert!(ev.data["server_now"].is_string());

    // Autosave never sends an event (6.11).
    let res = app
        .send(
            TestRequest::put(&format!(
                "/api/v1/student/attempts/{}/answers/{}",
                a.id, a.first_question
            ))
            .session(&ani)
            .header("x-attempt-session", &a.session)
            .json(json!({ "option_id": a.first_option, "client_seq": 1 })),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    // A student of a room nobody watches sends nothing here either.
    let budi = student(&app, "budi.sse", "Budi Santoso", t.class_id).await;
    start(&app, &budi, &other.code).await;
    sse.assert_quiet().await;

    // page_closed: a note, not a violation.
    assert_eq!(
        violation(&app, &ani, &a, "page_closed").await,
        StatusCode::OK
    );
    let ev = sse.next().await;
    assert_eq!(ev.data["cause"], "page_closed");
    assert_eq!(ev.data["item"]["page_closed_count"], 1);
    assert_eq!(ev.data["item"]["violation_count"], 0);

    // First violation → "Perlu ditegur".
    assert_eq!(
        violation(&app, &ani, &a, "tab_hidden").await,
        StatusCode::OK
    );
    let ev = sse.next().await;
    assert_eq!(ev.data["cause"], "violation");
    assert_eq!(ev.data["item"]["needs_attention"], true);
    assert_eq!(ev.data["item"]["violation_count"], 1);
    assert_eq!(ev.data["item"]["last_violation_kind"], "tab_hidden");

    // Resume on another device.
    let a = start(&app, &ani, &r.code).await;
    let ev = sse.next().await;
    assert_eq!(ev.data["cause"], "resumed");

    // Second violation submits.
    assert_eq!(
        violation(&app, &ani, &a, "window_blur").await,
        StatusCode::OK
    );
    let ev = sse.next().await;
    assert_eq!(ev.data["cause"], "submitted");
    assert_eq!(ev.data["item"]["status"], "submitted");
    assert_eq!(ev.data["item"]["submit_reason"], "focus_violation");
    assert_eq!(ev.data["item"]["needs_attention"], false);
    sse.assert_quiet().await;
}

#[tokio::test]
async fn manual_submit_and_room_close_reach_the_stream() {
    let app = TestApp::spawn().await;
    let t = teacher_with_assignment(&app, "guru.sse.close").await;
    let r = room(&app, &t, "UH Tutup SSE").await;
    let r2 = room(&app, &t, "UH Tetap Aktif").await;
    let ani = student(&app, "ani.sse.close", "Ani", t.class_id).await;
    let budi = student(&app, "budi.sse.close", "Budi", t.class_id).await;
    let (_, cookie) = proctor(&app, "pengawas.sse.close").await;

    let mut sse = open(
        &app,
        app.router(),
        &cookie,
        &format!("{},{}", r.code, r2.code),
    )
    .await;
    assert_eq!(sse.next().await.event, "snapshot");

    let a = start(&app, &ani, &r.code).await;
    assert_eq!(sse.next().await.data["cause"], "started");
    let res = app
        .send(
            TestRequest::post(&format!("/api/v1/student/attempts/{}/submit", a.id))
                .session(&ani)
                .header("x-attempt-session", &a.session),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    let ev = sse.next().await;
    assert_eq!(ev.data["cause"], "submitted");
    assert_eq!(ev.data["item"]["submit_reason"], "manual");

    start(&app, &budi, &r.code).await;
    assert_eq!(sse.next().await.data["cause"], "started");
    let res = app
        .send(
            TestRequest::post(&format!("/api/v1/teacher/rooms/{}/close", r.id)).session(&t.cookie),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let ev = sse.next().await;
    assert_eq!(ev.event, "room_closed");
    assert_eq!(ev.data["code"], r.code.as_str());
    assert!(ev.data["closed_at"].is_string());

    // The closed room is no longer followed; the other room still is.
    start(&app, &budi, &r2.code).await;
    let ev = sse.next().await;
    assert_eq!(ev.data["item"]["room_code"], r2.code.as_str());
}

#[tokio::test]
async fn sweeper_time_up_publishes_after_commit() {
    let app = TestApp::spawn().await;
    let t = teacher_with_assignment(&app, "guru.sse.sweep").await;
    let r = room(&app, &t, "UH Sweeper SSE").await;
    let ani = student(&app, "ani.sse.sweep", "Ani", t.class_id).await;
    let (_, cookie) = proctor(&app, "pengawas.sse.sweep").await;
    let a = start(&app, &ani, &r.code).await;

    let mut sse = open(&app, app.router(), &cookie, &r.code).await;
    assert_eq!(sse.next().await.event, "snapshot");
    sqlx::query("UPDATE attempts SET deadline_at = now() - interval '1 minute' WHERE id = $1")
        .bind(a.id.parse::<Uuid>().unwrap())
        .execute(app.pool())
        .await
        .unwrap();
    let report = sweep_due_and_publish(app.state(), OffsetDateTime::now_utc(), 3)
        .await
        .unwrap();
    assert_eq!(report.finalized, 1);
    let ev = sse.next().await;
    assert_eq!(ev.data["cause"], "submitted");
    assert_eq!(ev.data["item"]["submit_reason"], "time_up");
}

#[tokio::test]
async fn rolled_back_transaction_publishes_nothing() {
    let app = TestApp::spawn().await;
    let t = teacher_with_assignment(&app, "guru.sse.rollback").await;
    let r = room(&app, &t, "UH Rollback").await;
    let ani = student(&app, "ani.sse.rollback", "Ani", t.class_id).await;
    let (_, cookie) = proctor(&app, "pengawas.sse.rollback").await;
    let a = start(&app, &ani, &r.code).await;
    let mut sse = open(&app, app.router(), &cookie, &r.code).await;
    assert_eq!(sse.next().await.event, "snapshot");

    // The transactional core (finalize + close) never publishes by itself:
    // run it and roll back.
    let attempt_id: Uuid = a.id.parse().unwrap();
    let mut tx = app.pool().begin().await.unwrap();
    finalize_attempt(
        &mut tx,
        attempt_id,
        SubmitReason::Manual,
        OffsetDateTime::now_utc(),
    )
    .await
    .unwrap();
    close_room(
        &mut tx,
        r.id,
        None,
        "test_rollback",
        OffsetDateTime::now_utc(),
    )
    .await
    .unwrap();
    tx.rollback().await.unwrap();
    sse.assert_quiet().await;

    // A request refused mid-way (stale attempt session) rolls back too.
    let stale = Attempt {
        session: Uuid::now_v7().to_string(),
        ..a
    };
    assert_eq!(
        violation(&app, &ani, &stale, "tab_hidden").await,
        StatusCode::CONFLICT
    );
    sse.assert_quiet().await;

    // Nothing was written: the attempt is still running, the room active.
    let snap = app
        .send(
            TestRequest::get(&format!("/api/v1/monitor/snapshot?codes={}", r.code))
                .session(&cookie),
        )
        .await
        .json
        .unwrap();
    assert_eq!(snap["rooms"][0]["status"], "active");
    assert_eq!(snap["items"][0]["status"], "in_progress");
    assert_eq!(snap["items"][0]["violation_count"], 0);
}

/// The stream subscribes before it reads the snapshot: whatever commits
/// while it opens is either in the snapshot or delivered afterwards. With
/// students starting concurrently, snapshot + events must end with every
/// student in progress.
#[tokio::test]
async fn subscribing_before_the_snapshot_loses_no_event() {
    let app = Arc::new(TestApp::spawn().await);
    let t = teacher_with_assignment(&app, "guru.sse.race").await;
    let r = room(&app, &t, "UH Balapan").await;
    let mut cookies = Vec::new();
    for i in 0..12 {
        cookies.push(
            student(
                &app,
                &format!("siswa.race.{i}"),
                &format!("Siswa {i:02}"),
                t.class_id,
            )
            .await,
        );
    }
    let (_, cookie) = proctor(&app, "pengawas.sse.race").await;

    let starter = {
        let app = app.clone();
        let code = r.code.clone();
        tokio::spawn(async move {
            for c in cookies {
                start(&app, &c, &code).await;
            }
        })
    };
    // Open while the students are starting.
    tokio::time::sleep(Duration::from_millis(30)).await;
    let mut sse = open(&app, app.router(), &cookie, &r.code).await;
    starter.await.unwrap();

    let snap = sse.next().await;
    assert_eq!(snap.event, "snapshot");
    let mut seen: std::collections::HashMap<String, String> = snap.data["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| {
            (
                i["student_id"].as_str().unwrap().to_owned(),
                i["status"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    loop {
        match sse.next_within(QUIET_WAIT).await {
            None => break,
            Some(None) => panic!("stream berakhir"),
            Some(Some(frame)) if frame.event == "participant" => {
                assert_no_leak(&frame.data);
                let item = &frame.data["item"];
                seen.insert(
                    item["student_id"].as_str().unwrap().to_owned(),
                    item["status"].as_str().unwrap().to_owned(),
                );
            }
            Some(Some(_)) => {}
        }
    }
    assert_eq!(seen.len(), 12);
    assert!(
        seen.values().all(|s| s == "in_progress"),
        "ada siswa yang terlewat: {seen:?}"
    );
}

#[tokio::test]
async fn lagged_stream_gets_a_fresh_snapshot() {
    let app = TestApp::spawn().await;
    let t = teacher_with_assignment(&app, "guru.sse.lag").await;
    let r = room(&app, &t, "UH Lag").await;
    let (_, cookie) = proctor(&app, "pengawas.sse.lag").await;
    let mut sse = open(&app, app.router(), &cookie, &r.code).await;
    // Overflow the 256-event buffer before the client reads anything.
    for _ in 0..300 {
        app.state().monitor_hub.send(
            r.id,
            MonitorEvent::RoomClosed(MonitorRoomClosedEvent {
                code: "ZZZZZZ".to_owned(),
                closed_at: OffsetDateTime::now_utc(),
            }),
        );
    }
    assert_eq!(sse.next().await.event, "snapshot");
    let again = sse.next().await;
    assert_eq!(
        again.event, "snapshot",
        "Lagged harus dijawab snapshot baru"
    );
    assert_eq!(again.data["rooms"][0]["code"], r.code.as_str());
}

#[tokio::test]
async fn deactivated_account_or_logout_ends_the_stream_at_heartbeat() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    let admin = app.login("admin", DEFAULT_PASSWORD).await;
    let t = teacher_with_assignment(&app, "guru.sse.deact").await;
    let r = room(&app, &t, "UH Nonaktif").await;
    let router = router_with(&app, |s| s.monitor_heartbeat = Duration::from_millis(150));

    // Heartbeat comments flow while the session is valid.
    let (proctor_id, cookie) = proctor(&app, "pengawas.sse.deact").await;
    let mut sse = open(&app, router.clone(), &cookie, &r.code).await;
    assert_eq!(sse.next().await.event, "snapshot");
    let ping = sse.next_within(FRAME_WAIT).await.unwrap().unwrap();
    assert_eq!(ping.event, "comment");

    let res = app
        .send(
            TestRequest::post(&format!("/api/v1/admin/proctors/{proctor_id}/deactivate"))
                .session(&admin),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    sse.assert_ends().await;

    // Logout ends the teacher's stream the same way.
    let mut sse = open(&app, router.clone(), &t.cookie, &r.code).await;
    assert_eq!(sse.next().await.event, "snapshot");
    let res = app
        .send(TestRequest::post("/api/v1/auth/logout").session(&t.cookie))
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    sse.assert_ends().await;
}

#[tokio::test]
async fn stream_limit_answers_429_and_frees_slots() {
    let app = TestApp::spawn().await;
    let t = teacher_with_assignment(&app, "guru.sse.limit").await;
    let r = room(&app, &t, "UH Batas").await;
    let (_, cookie) = proctor(&app, "pengawas.sse.limit").await;
    let router = router_with(&app, |s| {
        s.monitor_streams = Arc::new(tokio::sync::Semaphore::new(1));
    });

    let mut first = open(&app, router.clone(), &cookie, &r.code).await;
    assert_eq!(first.next().await.event, "snapshot");
    let res = app
        .send_via(router.clone(), events_request(&cookie, &r.code))
        .await;
    assert_eq!(res.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(res.code(), Some("RATE_LIMITED"));
    // The polling fallback keeps working.
    let res = app
        .send_via(
            router.clone(),
            TestRequest::get(&format!("/api/v1/monitor/snapshot?codes={}", r.code))
                .session(&cookie),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);

    // A closed connection frees its slot and leaves the room channel.
    drop(first);
    assert_eq!(app.state().monitor_hub.room_count(), 0);
    let mut again = open(&app, router, &cookie, &r.code).await;
    assert_eq!(again.next().await.event, "snapshot");
}
