//! S8: `/teacher/rooms/{id}/progress`, `/results`, `/results.xlsx` and the
//! room list progress (FR-32–FR-35, FR-39–FR-40, ADR-06, `docs/TRD.md` 6.10
//! & 7): role matrix, ownership, participant set (target classes ∪
//! attempts, class snapshot), server-clock remaining time, `page_closed`
//! kept apart from violations, and the `.xlsx` export (typed cells: no
//! formulas, NISN as text).

use std::time::Duration;

use std::io::{Cursor, Read};

use axum::http::{Method, StatusCode, header};
use boemi_domain::auth::Role;
use boemi_test_support::{
    TestApp, TestRequest, TestResponse, UserBuilder, assert_role_matrix, seed_class,
    teacher_with_assignment,
};
use calamine::{Data, Reader, Xlsx};
use serde_json::{Value, json};
use sqlx::PgPool;
use time::{Duration as TimeDuration, OffsetDateTime};
use uuid::Uuid;

struct Fixture {
    app: TestApp,
    cookie: String,
    class_id: Uuid,
    room_id: Uuid,
}

async fn setup(username: &str) -> Fixture {
    let app = TestApp::spawn().await;
    let t = teacher_with_assignment(&app, username).await;
    let res = app
        .send(
            TestRequest::post("/api/v1/teacher/rooms")
                .session(&t.cookie)
                .json(json!({
                    "title": "UH 1: Pecahan",
                    "subject_id": t.subject_id,
                    "target_class_ids": [t.class_id],
                    "duration_minutes": 30,
                })),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    let room_id: Uuid = res.str("id").parse().unwrap();
    for body in ["Soal 1", "Soal 2"] {
        let res = app
            .send(
                TestRequest::post(&format!("/api/v1/teacher/rooms/{room_id}/questions"))
                    .session(&t.cookie)
                    .json(json!({
                        "body": body,
                        "options": [
                            { "body": "A", "is_correct": true },
                            { "body": "B", "is_correct": false },
                        ]
                    })),
            )
            .await;
        assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    }
    Fixture {
        app,
        cookie: t.cookie,
        class_id: t.class_id,
        room_id,
    }
}

impl Fixture {
    async fn get(&self, suffix: &str) -> TestResponse {
        self.app
            .send(
                TestRequest::get(&format!("/api/v1/teacher/rooms/{}{suffix}", self.room_id))
                    .session(&self.cookie),
            )
            .await
    }

    async fn post(&self, action: &str) -> TestResponse {
        let res = self
            .app
            .send(
                TestRequest::post(&format!("/api/v1/teacher/rooms/{}/{action}", self.room_id))
                    .session(&self.cookie),
            )
            .await;
        assert_eq!(res.status, StatusCode::OK, "{action}: {:?}", res.json);
        res
    }

    fn pool(&self) -> &PgPool {
        self.app.pool()
    }
}

async fn student(app: &TestApp, username: &str, name: &str, nisn: &str, class_id: Uuid) -> Uuid {
    UserBuilder::new(Role::Student)
        .username(username)
        .full_name(name)
        .nisn(nisn)
        .class_id(class_id)
        .insert(app)
        .await
        .id
}

#[derive(Default)]
struct AttemptSpec {
    deadline_in: Option<TimeDuration>,
    /// (`submit_reason`, correct, score)
    submitted: Option<(&'static str, i32, i32)>,
    violations: i32,
    page_closed: i32,
}

async fn attempt(
    pool: &PgPool,
    room_id: Uuid,
    student_id: Uuid,
    class_id: Uuid,
    spec: AttemptSpec,
) {
    let id = Uuid::now_v7();
    let now = OffsetDateTime::now_utc();
    let started = now - TimeDuration::minutes(5);
    let deadline = now + spec.deadline_in.unwrap_or(TimeDuration::minutes(25));
    sqlx::query(
        "INSERT INTO attempts (id, room_id, student_id, class_id_snapshot, started_at, deadline_at,
           total_questions, question_order, option_order, active_session_id, violation_count)
         VALUES ($1, $2, $3, $4, $5, $6, 2, '{}', '{}'::jsonb, $7, $8)",
    )
    .bind(id)
    .bind(room_id)
    .bind(student_id)
    .bind(class_id)
    .bind(started)
    .bind(deadline)
    .bind(Uuid::now_v7())
    .bind(spec.violations)
    .execute(pool)
    .await
    .unwrap();
    if let Some((reason, correct, score)) = spec.submitted {
        sqlx::query(
            "UPDATE attempts SET submitted_at = $2, submit_reason = $3::submit_reason,
               correct_count = $4, score = $5 WHERE id = $1",
        )
        .bind(id)
        .bind(now - TimeDuration::minutes(1))
        .bind(reason)
        .bind(correct)
        .bind(score)
        .execute(pool)
        .await
        .unwrap();
    }
    let kinds = std::iter::repeat_n("page_closed", spec.page_closed as usize)
        .chain(std::iter::repeat_n("tab_hidden", spec.violations as usize));
    for kind in kinds {
        sqlx::query(
            "INSERT INTO focus_violations (id, attempt_id, kind, occurred_at)
             VALUES ($1, $2, $3::violation_kind, now())",
        )
        .bind(Uuid::now_v7())
        .bind(id)
        .bind(kind)
        .execute(pool)
        .await
        .unwrap();
    }
}

fn item<'a>(items: &'a [Value], name: &str) -> &'a Value {
    items
        .iter()
        .find(|i| i["full_name"] == name)
        .unwrap_or_else(|| panic!("{name} tidak ada di {items:?}"))
}

#[tokio::test]
async fn report_endpoints_reject_wrong_roles() {
    let app = TestApp::spawn().await;
    let missing = Uuid::now_v7();
    for suffix in ["progress", "results", "results.xlsx"] {
        assert_role_matrix(
            &app,
            app.router(),
            Method::GET,
            &format!("/api/v1/teacher/rooms/{missing}/{suffix}"),
            None,
            &[Role::Teacher],
        )
        .await;
    }
}

#[tokio::test]
async fn another_teachers_room_is_forbidden_and_missing_is_not_found() {
    let f = setup("guru.pemilik").await;
    let other = teacher_with_assignment(&f.app, "guru.lain").await;
    for suffix in ["progress", "results", "results.xlsx"] {
        let res = f
            .app
            .send(
                TestRequest::get(&format!("/api/v1/teacher/rooms/{}/{suffix}", f.room_id))
                    .session(&other.cookie),
            )
            .await;
        assert_eq!(res.status, StatusCode::FORBIDDEN, "{suffix}");
        assert_eq!(res.code(), Some("FORBIDDEN"));
        let res = f
            .app
            .send(
                TestRequest::get(&format!(
                    "/api/v1/teacher/rooms/{}/{suffix}",
                    Uuid::now_v7()
                ))
                .session(&f.cookie),
            )
            .await;
        assert_eq!(res.status, StatusCode::NOT_FOUND, "{suffix}");
    }
}

/// A (belum mulai), B (mengerjakan, 1 pelanggaran + 2 tutup halaman),
/// C (mengirim), D (luar kelas sasaran), F (pindah kelas setelah mengerjakan),
/// E (nonaktif di kelas sasaran, tanpa attempt → bukan peserta).
async fn populate(f: &Fixture) {
    let pool = f.pool();
    let other_class = seed_class(&f.app, "9Z", "2026/2027").await;
    student(&f.app, "s.a", "Ani", "0000000001", f.class_id).await;
    let b = student(&f.app, "s.b", "Budi", "0000000002", f.class_id).await;
    let c = student(&f.app, "s.c", "Cici", "0000000003", f.class_id).await;
    let d = student(&f.app, "s.d", "Dodi", "0000000004", other_class).await;
    UserBuilder::new(Role::Student)
        .username("s.e")
        .full_name("Eka")
        .nisn("0000000005")
        .class_id(f.class_id)
        .inactive()
        .insert(&f.app)
        .await;
    let fani = student(&f.app, "s.f", "Fani", "0000000006", f.class_id).await;

    attempt(
        pool,
        f.room_id,
        b,
        f.class_id,
        AttemptSpec {
            deadline_in: Some(TimeDuration::minutes(10)),
            violations: 1,
            page_closed: 2,
            ..Default::default()
        },
    )
    .await;
    attempt(
        pool,
        f.room_id,
        c,
        f.class_id,
        AttemptSpec {
            submitted: Some(("manual", 2, 100)),
            ..Default::default()
        },
    )
    .await;
    attempt(
        pool,
        f.room_id,
        d,
        other_class,
        AttemptSpec {
            submitted: Some(("time_up", 1, 50)),
            ..Default::default()
        },
    )
    .await;
    attempt(
        pool,
        f.room_id,
        fani,
        f.class_id,
        AttemptSpec {
            submitted: Some(("focus_violation", 0, 0)),
            violations: 2,
            ..Default::default()
        },
    )
    .await;
    // Fani pindah ke 9Z setelah mengerjakan: rekap tetap memakai kelas lama.
    sqlx::query("UPDATE users SET class_id = $1 WHERE id = $2")
        .bind(other_class)
        .bind(fani)
        .execute(pool)
        .await
        .unwrap();
}

#[tokio::test]
async fn progress_lists_participants_with_server_remaining_time() {
    let f = setup("guru.progres").await;
    f.post("activate").await;
    populate(&f).await;

    let res = f.get("/progress").await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let body = res.json.unwrap();
    assert_eq!(body["room_status"], "active");
    assert_eq!(
        body["counts"],
        json!({ "participants": 5, "not_started": 1, "in_progress": 1, "submitted": 3 })
    );
    let items = body["items"].as_array().unwrap();
    assert!(
        items.iter().all(|i| i["full_name"] != "Eka"),
        "siswa nonaktif tanpa attempt bukan peserta"
    );
    assert!(
        items.iter().all(|i| i.get("score").is_none()),
        "progres tanpa nilai"
    );

    let ani = item(items, "Ani");
    assert_eq!(ani["status"], "not_started");
    assert!(ani["remaining_seconds"].is_null());

    let budi = item(items, "Budi");
    assert_eq!(budi["status"], "in_progress");
    let remaining = budi["remaining_seconds"].as_i64().unwrap();
    assert!(
        (590..=600).contains(&remaining),
        "sisa waktu dari jam server: {remaining}"
    );
    assert_eq!(budi["violation_count"], 1);
    assert_eq!(
        budi["page_closed_count"], 2,
        "tutup halaman dicatat terpisah"
    );

    let dodi = item(items, "Dodi");
    assert_eq!(
        dodi["class"]["name"], "9Z",
        "luar kelas sasaran dengan kelasnya sendiri"
    );
    assert_eq!(dodi["in_target_class"], false);

    let fani = item(items, "Fani");
    assert_eq!(
        fani["class"]["name"], "K-guru.progres",
        "kelas saat mengerjakan"
    );
    assert_eq!(fani["in_target_class"], true);
    assert_eq!(fani["submit_reason"], "focus_violation");

    // Daftar room (FR-39): peserta termasuk siswa luar kelas sasaran,
    // rata-rata dari attempt terkirim sudah terlihat guru saat Aktif.
    let list = f
        .app
        .send(TestRequest::get("/api/v1/teacher/rooms").session(&f.cookie))
        .await;
    let room = &list.json.unwrap()["items"][0];
    assert_eq!(room["progress"]["participants"], 5);
    assert_eq!(room["progress"]["submitted"], 3);
    assert_eq!(
        room["progress"]["expected"], 3,
        "expected lama tidak berubah"
    );
    assert_eq!(room["average_score"], 50.0);
}

#[tokio::test]
async fn results_summarise_scores_for_active_and_closed_rooms() {
    let f = setup("guru.rekap").await;
    let draft = f.get("/results").await;
    assert_eq!(draft.status, StatusCode::CONFLICT);
    assert_eq!(draft.code(), Some("ROOM_LOCKED"));
    assert_eq!(
        draft.message(),
        Some("Rekap tersedia setelah room diaktifkan")
    );
    assert_eq!(f.get("/results.xlsx").await.status, StatusCode::CONFLICT);
    // Progres tetap bisa dibuka saat Draf (daftar siswa kelas sasaran).
    assert_eq!(f.get("/progress").await.status, StatusCode::OK);

    f.post("activate").await;
    populate(&f).await;
    let res = f.get("/results").await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let body = res.json.unwrap();
    assert_eq!(body["room_status"], "active");
    assert_eq!(body["question_count"], 2);
    assert_eq!(
        body["summary"],
        json!({
            "participants": 5, "submitted": 3, "average_score": 50.0,
            "highest_score": 100, "lowest_score": 0
        })
    );
    let items = body["items"].as_array().unwrap();
    assert!(
        item(items, "Budi")["score"].is_null(),
        "masih mengerjakan: belum ada nilai"
    );
    assert_eq!(item(items, "Cici")["score"], 100);
    assert_eq!(item(items, "Cici")["correct_count"], 2);
    assert_eq!(item(items, "Dodi")["submit_reason"], "time_up");
    assert_eq!(item(items, "Dodi")["class"]["name"], "9Z");

    f.post("close").await;
    let closed = f.get("/results").await.json.unwrap();
    assert_eq!(closed["room_status"], "closed");
    assert_eq!(
        closed["summary"]["submitted"], 4,
        "Budi dikirim saat room ditutup"
    );
    let items = closed["items"].as_array().unwrap();
    assert_eq!(item(items, "Budi")["submit_reason"], "room_closed");
    assert_eq!(item(items, "Ani")["status"], "not_started");
}

const XLSX_TYPE: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";

/// Reads the single sheet of an exported workbook back as typed cells.
fn read_xlsx(bytes: &[u8]) -> Vec<Vec<Data>> {
    let mut book: Xlsx<_> = Xlsx::new(Cursor::new(bytes.to_vec())).expect("xlsx utuh");
    assert_eq!(book.sheet_names(), ["Nilai"]);
    let range = book.worksheet_range("Nilai").unwrap();
    range.rows().map(<[Data]>::to_vec).collect()
}

fn text(cell: &Data) -> &str {
    match cell {
        Data::String(v) => v,
        other => panic!("sel bukan teks: {other:?}"),
    }
}

/// Number of formula cells a spreadsheet app would find in the sheet.
fn formula_count(bytes: &[u8]) -> usize {
    let mut book: Xlsx<_> = Xlsx::new(Cursor::new(bytes.to_vec())).unwrap();
    let formulas = book.worksheet_formula("Nilai").unwrap();
    formulas.cells().filter(|(_, _, f)| !f.is_empty()).count()
}

#[tokio::test]
async fn xlsx_has_typed_cells_nisn_as_text_and_not_taken_rows() {
    let f = setup("guru.xlsx").await;
    f.post("activate").await;
    let names = [
        ("s.f1", "=HYPERLINK(\"http://evil\";\"klik\")", "0012345678"),
        ("s.f2", "+1 Budi", "0012345679"),
        ("s.f3", "-2 Cici", "0012345680"),
        ("s.f4", "@SUM(A1) Dodi", "0012345681"),
    ];
    for (i, (username, name, nisn)) in names.iter().enumerate() {
        let id = student(&f.app, username, name, nisn, f.class_id).await;
        if i < 3 {
            attempt(
                f.pool(),
                f.room_id,
                id,
                f.class_id,
                AttemptSpec {
                    submitted: Some(("manual", 1, 50)),
                    ..Default::default()
                },
            )
            .await;
        }
    }
    f.post("close").await;

    let res = f.get("/results.xlsx").await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.headers[header::CONTENT_TYPE], XLSX_TYPE);
    let disposition = res.headers[header::CONTENT_DISPOSITION].to_str().unwrap();
    assert!(
        disposition.starts_with("attachment; filename=\"nilai-")
            && disposition.contains("-uh-1-pecahan-")
            && disposition.ends_with(".xlsx\""),
        "{disposition}"
    );
    assert!(res.bytes.starts_with(b"PK"), "xlsx adalah arsip zip");

    let rows = read_xlsx(&res.bytes);
    let header: Vec<&str> = rows[0].iter().map(text).collect();
    assert_eq!(
        header,
        [
            "Nama",
            "NISN",
            "Kelas",
            "Nilai",
            "Jumlah Benar",
            "Jumlah Soal",
            "Waktu Mulai",
            "Waktu Submit",
            "Cara Submit",
            "Jumlah Pelanggaran",
            "Amnesti"
        ]
    );
    assert_eq!(rows.len(), 5);
    for row in &rows[1..] {
        assert_eq!(row.len(), 11, "{row:?}");
        // NISN: teks, angka 0 di depan tidak hilang.
        let nisn = text(&row[1]);
        assert!(nisn.len() == 10 && nisn.starts_with("00"), "{nisn}");
    }
    let by_name = |part: &str| {
        rows.iter()
            .find(|r| text(&r[0]).contains(part))
            .unwrap()
            .clone()
    };
    // Nama apa adanya, sebagai teks: tanpa prefiks dan tidak pernah jadi rumus.
    assert_eq!(
        text(&by_name("HYPERLINK")[0]),
        "=HYPERLINK(\"http://evil\";\"klik\")"
    );
    assert_eq!(text(&by_name("Cici")[0]), "-2 Cici");
    assert_eq!(text(&by_name("Dodi")[0]), "@SUM(A1) Dodi");
    assert_eq!(formula_count(&res.bytes), 0, "tidak boleh ada sel rumus");

    let budi = by_name("Budi");
    assert_eq!(text(&budi[0]), "+1 Budi");
    assert_eq!(text(&budi[2]), "K-guru.xlsx");
    assert_eq!(
        &budi[3..6],
        [Data::Float(50.0), Data::Float(1.0), Data::Float(2.0)],
        "nilai dan jumlah berupa angka"
    );
    assert!(
        matches!(budi[6], Data::DateTime(_)) && matches!(budi[7], Data::DateTime(_)),
        "waktu berupa tanggal-jam: {:?}",
        &budi[6..8]
    );
    assert_eq!(text(&budi[8]), "Dikirim siswa");
    let dodi = by_name("Dodi");
    assert_eq!(
        &dodi[3..],
        [
            Data::Empty,
            Data::Empty,
            Data::Float(2.0),
            Data::Empty,
            Data::Empty,
            Data::String("Tidak mengerjakan".into()),
            Data::Float(0.0),
            Data::Float(0.0)
        ]
    );

    let audited: Vec<Value> = sqlx::query_scalar(
        "SELECT payload FROM audit_logs WHERE action = 'room.results_exported' AND entity_id = $1",
    )
    .bind(f.room_id.to_string())
    .fetch_all(f.pool())
    .await
    .unwrap();
    assert_eq!(audited.len(), 1);
    assert_eq!(audited[0]["format"], "xlsx");
}

/// Times are written in the school's offset (`REPORT_UTC_OFFSET`, +07:00 in
/// tests), not UTC.
#[tokio::test]
async fn xlsx_times_use_the_school_offset() {
    let f = setup("guru.jam").await;
    f.post("activate").await;
    let id = student(&f.app, "s.jam", "Jam", "0012345690", f.class_id).await;
    attempt(
        f.pool(),
        f.room_id,
        id,
        f.class_id,
        AttemptSpec {
            submitted: Some(("manual", 2, 100)),
            ..Default::default()
        },
    )
    .await;
    let started: OffsetDateTime =
        sqlx::query_scalar("SELECT started_at FROM attempts WHERE student_id = $1")
            .bind(id)
            .fetch_one(f.pool())
            .await
            .unwrap();
    let rows = read_xlsx(&f.get("/results.xlsx").await.bytes);
    let row = rows.iter().find(|r| text(&r[0]) == "Jam").unwrap();
    let Data::DateTime(cell) = &row[6] else {
        panic!("bukan tanggal-jam: {:?}", row[6]);
    };
    let offset = f.app.state().config.report_utc_offset;
    let local = started.to_offset(offset);
    // Excel serial: days since 1899-12-30, fraction = time of day.
    let epoch = time::macros::date!(1899 - 12 - 30);
    let days = (local.date() - epoch).whole_days() as f64;
    let seconds = f64::from(local.hour()) * 3600.0
        + f64::from(local.minute()) * 60.0
        + f64::from(local.second());
    assert!(
        (cell.as_f64() - (days + seconds / 86_400.0)).abs() < 1.0 / 86_400.0,
        "{} vs {local}",
        cell.as_f64()
    );
}

#[tokio::test]
async fn xlsx_holds_hundreds_of_rows() {
    let f = setup("guru.besar").await;
    f.post("activate").await;
    sqlx::query(
        "INSERT INTO users (id, role, username, password_hash, full_name, nisn, class_id, status)
         SELECT gen_random_uuid(), 'student', 'massal' || g, 'x',
                'Siswa Massal ' || lpad(g::text, 4, '0'), lpad(g::text, 10, '0'), $1, 'active'
           FROM generate_series(1, 600) g",
    )
    .bind(f.class_id)
    .execute(f.pool())
    .await
    .unwrap();

    let res = f.get("/results.xlsx").await;
    assert_eq!(res.status, StatusCode::OK);
    let rows = read_xlsx(&res.bytes);
    assert_eq!(rows.len(), 601);
    assert_eq!(text(&rows[1][1]), "0000000001");
    assert!(
        rows[1..].iter().all(|r| text(&r[8]) == "Belum mulai"),
        "room Aktif: belum mulai"
    );
}

/// Browsers and Caddy always send `Accept-Encoding: gzip`; the download must
/// come through `CompressionLayer` complete (regression found in S9: the
/// body was cut off after its last chunk).
#[tokio::test]
async fn xlsx_survives_gzip_compression() {
    let f = setup("guru.gzip").await;
    f.post("activate").await;
    let path = format!("/api/v1/teacher/rooms/{}/results.xlsx", f.room_id);
    let res = f
        .app
        .send(
            TestRequest::get(&path)
                .session(&f.cookie)
                .header("accept-encoding", "gzip"),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    let bytes = if res.headers.get(header::CONTENT_ENCODING).is_some() {
        assert_eq!(res.headers[header::CONTENT_ENCODING], "gzip");
        let mut out = Vec::new();
        flate2::read::GzDecoder::new(res.bytes.as_slice())
            .read_to_end(&mut out)
            .expect("gzip utuh");
        out
    } else {
        res.bytes.clone()
    };
    assert_eq!(read_xlsx(&bytes).len(), 1, "hanya baris judul");
}

#[tokio::test]
async fn second_concurrent_export_is_rate_limited() {
    let f = setup("guru.antre").await;
    f.post("activate").await;
    let mut state = f.app.state().clone();
    state.results_export_wait = Duration::from_millis(50);
    let router = boemi_api::build_router(state.clone());
    let held = state
        .results_export_slot
        .clone()
        .acquire_owned()
        .await
        .unwrap();
    let path = format!("/api/v1/teacher/rooms/{}/results.xlsx", f.room_id);
    let busy = f
        .app
        .send_via(router.clone(), TestRequest::get(&path).session(&f.cookie))
        .await;
    assert_eq!(busy.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(busy.code(), Some("RATE_LIMITED"));
    drop(held);
    let ok = f
        .app
        .send_via(router, TestRequest::get(&path).session(&f.cookie))
        .await;
    assert_eq!(ok.status, StatusCode::OK);
}
