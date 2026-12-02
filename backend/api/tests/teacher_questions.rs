//! `/teacher/rooms/{id}/questions*` (FR-11–FR-13, FR-07, ADR-07) and the
//! preview (FR-15): CRUD, limits, reorder, lock, ownership, no `is_correct`
//! in the student DTO.

use axum::http::{Method, StatusCode};
use boemi_domain::auth::Role;
use boemi_test_support::{TestApp, TestRequest, assert_role_matrix, teacher_with_assignment};
use serde_json::{Value, json};
use uuid::Uuid;

async fn room(app: &TestApp, cookie: &str, subject_id: Uuid) -> String {
    let res = app
        .send(
            TestRequest::post("/api/v1/teacher/rooms")
                .session(cookie)
                .json(json!({ "title": "UH", "subject_id": subject_id, "duration_minutes": 30 })),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    res.str("id").to_owned()
}

fn question(body: &str, correct: usize) -> Value {
    json!({
        "body": body,
        "options": [
            { "body": "A", "is_correct": correct == 0 },
            { "body": "B", "is_correct": correct == 1 },
            { "body": "C", "is_correct": correct == 2 },
        ]
    })
}

async fn add(app: &TestApp, cookie: &str, room_id: &str, body: Value) -> Value {
    let res = app
        .send(
            TestRequest::post(&format!("/api/v1/teacher/rooms/{room_id}/questions"))
                .session(cookie)
                .json(body),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.json);
    res.json.unwrap()
}

// Role matrices are split across tests: each login counts against the
// 10/minute limiter of one TestApp.
#[tokio::test]
async fn only_teachers_reach_question_list_and_create() {
    let app = TestApp::spawn().await;
    let base = format!("/api/v1/teacher/rooms/{}/questions", Uuid::now_v7());
    assert_role_matrix(
        &app,
        app.router(),
        Method::GET,
        &base,
        None,
        &[Role::Teacher],
    )
    .await;
    assert_role_matrix(
        &app,
        app.router(),
        Method::POST,
        &base,
        Some(question("Soal", 0)),
        &[Role::Teacher],
    )
    .await;
    assert_role_matrix(
        &app,
        app.router(),
        Method::PUT,
        &format!("{base}/order"),
        Some(json!({ "question_ids": [] })),
        &[Role::Teacher],
    )
    .await;
}

#[tokio::test]
async fn only_teachers_reach_question_update_and_delete() {
    let app = TestApp::spawn().await;
    let path = format!(
        "/api/v1/teacher/rooms/{}/questions/{}",
        Uuid::now_v7(),
        Uuid::now_v7()
    );
    assert_role_matrix(
        &app,
        app.router(),
        Method::PATCH,
        &path,
        Some(question("Soal", 0)),
        &[Role::Teacher],
    )
    .await;
    assert_role_matrix(
        &app,
        app.router(),
        Method::DELETE,
        &path,
        None,
        &[Role::Teacher],
    )
    .await;
}

#[tokio::test]
async fn crud_keeps_positions_and_question_count() {
    let app = TestApp::spawn().await;
    let t = teacher_with_assignment(&app, "guru.q").await;
    let room_id = room(&app, &t.cookie, t.subject_id).await;
    let base = format!("/api/v1/teacher/rooms/{room_id}/questions");

    let q1 = add(&app, &t.cookie, &room_id, question(" Soal 1 ", 0)).await;
    let q2 = add(&app, &t.cookie, &room_id, question("Soal 2", 1)).await;
    let q3 = add(&app, &t.cookie, &room_id, question("Soal 3", 2)).await;
    assert_eq!(q1["position"], 1);
    assert_eq!(q1["body"], "Soal 1", "teks dipangkas");
    assert_eq!(q3["position"], 3);
    assert_eq!(q2["options"][1]["is_correct"], true);
    assert_eq!(q2["options"][1]["position"], 2);

    let res = app.send(TestRequest::get(&base).session(&t.cookie)).await;
    let list = res.json.unwrap();
    assert_eq!(list["items"].as_array().unwrap().len(), 3);
    assert_eq!(list["questions_editable"], true);
    assert_eq!(list["max_questions"], 100);
    assert_eq!(list["max_options"], 5);

    let res = app
        .send(TestRequest::get(&format!("/api/v1/teacher/rooms/{room_id}")).session(&t.cookie))
        .await;
    assert_eq!(res.json.unwrap()["question_count"], 3);

    // Update replaces options wholesale.
    let qid2 = q2["id"].as_str().unwrap();
    let res = app
        .send(
            TestRequest::patch(&format!("{base}/{qid2}"))
                .session(&t.cookie)
                .json(json!({
                    "body": "Soal 2 revisi",
                    "options": [
                        { "body": "Ya", "is_correct": true },
                        { "body": "Tidak" },
                    ]
                })),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let updated = res.json.unwrap();
    assert_eq!(updated["body"], "Soal 2 revisi");
    assert_eq!(updated["options"].as_array().unwrap().len(), 2);
    assert_eq!(updated["position"], 2, "posisi tidak berubah");

    // Delete the first; the rest close the gap.
    let qid1 = q1["id"].as_str().unwrap();
    let res = app
        .send(TestRequest::delete(&format!("{base}/{qid1}")).session(&t.cookie))
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    let res = app.send(TestRequest::get(&base).session(&t.cookie)).await;
    let items = res.json.unwrap()["items"].as_array().unwrap().clone();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0]["id"], q2["id"]);
    assert_eq!(items[0]["position"], 1);
    assert_eq!(items[1]["position"], 2);
    let res = app
        .send(TestRequest::get(&format!("/api/v1/teacher/rooms/{room_id}")).session(&t.cookie))
        .await;
    assert_eq!(res.json.unwrap()["question_count"], 2);

    // Reorder: permutation required.
    let res = app
        .send(
            TestRequest::put(&format!("{base}/order"))
                .session(&t.cookie)
                .json(json!({ "question_ids": [q3["id"], q2["id"]] })),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.json);
    let items = res.json.unwrap()["items"].as_array().unwrap().clone();
    assert_eq!(items[0]["id"], q3["id"]);
    assert_eq!(items[0]["position"], 1);
    let res = app
        .send(
            TestRequest::put(&format!("{base}/order"))
                .session(&t.cookie)
                .json(json!({ "question_ids": [q3["id"]] })),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(res.field_message("question_ids").is_some());

    // Unknown question in this room → 404.
    let res = app
        .send(TestRequest::delete(&format!("{base}/{}", Uuid::now_v7())).session(&t.cookie))
        .await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);

    let n: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_logs WHERE action IN ('question.created','question.updated','question.deleted','questions.reordered')",
    )
    .fetch_one(app.pool())
    .await
    .unwrap();
    assert_eq!(n, 6);
}

#[tokio::test]
async fn validation_rules_and_limits() {
    let app = TestApp::spawn().await;
    let t = teacher_with_assignment(&app, "guru.v").await;
    let room_id = room(&app, &t.cookie, t.subject_id).await;
    let base = format!("/api/v1/teacher/rooms/{room_id}/questions");
    let post = |body: Value| TestRequest::post(&base).session(&t.cookie).json(body);

    // No key, blank option, too few options.
    let res = app
        .send(post(json!({ "body": "", "options": [{ "body": " " }] })))
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.field_message("body"), Some("Teks soal wajib diisi"));
    assert_eq!(
        res.field_message("options[0].body"),
        Some("Opsi harus berisi teks atau gambar")
    );
    assert!(res.field_message("options").is_some());

    // Six options.
    let six: Vec<Value> = (0..6)
        .map(|i| json!({ "body": "x", "is_correct": i == 0 }))
        .collect();
    let res = app.send(post(json!({ "body": "S", "options": six }))).await;
    assert_eq!(
        res.field_message("options"),
        Some("Soal harus punya 2–5 opsi jawaban")
    );

    // Two keys.
    let res = app
        .send(post(json!({ "body": "S", "options": [
            { "body": "a", "is_correct": true }, { "body": "b", "is_correct": true }] })))
        .await;
    assert_eq!(
        res.field_message("options"),
        Some("Tandai tepat satu kunci jawaban")
    );

    // Unknown image key (not produced by the upload endpoint).
    let res = app
        .send(post(
            json!({ "body": "S", "image_key": "questions/zzz/full.webp", "options": [
            { "body": "a", "is_correct": true }, { "image_key": "../../etc/passwd" }] }),
        ))
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        res.field_message("image_key"),
        Some("Gambar tidak ditemukan. Unggah ulang.")
    );
    assert_eq!(
        res.field_message("options[1].image_key"),
        Some("Gambar tidak ditemukan. Unggah ulang.")
    );

    // Max questions (ROOM_MAX_QUESTIONS): fill to the limit directly, then one more.
    let limit = i64::from(app.config().room_max_questions);
    let rid = Uuid::parse_str(&room_id).unwrap();
    for i in 1..=limit {
        sqlx::query("INSERT INTO questions (id, room_id, position, body) VALUES ($1, $2, $3, 'x')")
            .bind(Uuid::now_v7())
            .bind(rid)
            .bind(i as i32)
            .execute(app.pool())
            .await
            .unwrap();
    }
    let res = app.send(post(question("Soal 101", 0))).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        res.field_message("questions"),
        Some("Maksimal 100 soal per room")
    );
}

#[tokio::test]
async fn locked_room_rejects_every_question_mutation() {
    let app = TestApp::spawn().await;
    let t = teacher_with_assignment(&app, "guru.l").await;
    let room_id = room(&app, &t.cookie, t.subject_id).await;
    let base = format!("/api/v1/teacher/rooms/{room_id}/questions");
    let q = add(&app, &t.cookie, &room_id, question("Soal", 0)).await;
    let qid = q["id"].as_str().unwrap();

    sqlx::query(
        "UPDATE rooms SET status = 'active', locked_at = now(), activated_at = now() WHERE id = $1",
    )
    .bind(Uuid::parse_str(&room_id).unwrap())
    .execute(app.pool())
    .await
    .unwrap();

    for req in [
        TestRequest::post(&base).json(question("Baru", 0)),
        TestRequest::patch(&format!("{base}/{qid}")).json(question("Ubah", 1)),
        TestRequest::delete(&format!("{base}/{qid}")),
        TestRequest::put(&format!("{base}/order")).json(json!({ "question_ids": [qid] })),
    ] {
        let res = app.send(req.session(&t.cookie)).await;
        assert_eq!(res.status, StatusCode::CONFLICT, "{:?}", res.json);
        assert_eq!(res.code(), Some("ROOM_LOCKED"));
        assert_eq!(
            res.message(),
            Some("Soal tidak bisa diubah setelah ujian diaktifkan")
        );
    }
    // Reading is still allowed; editor shows the lock.
    let res = app.send(TestRequest::get(&base).session(&t.cookie)).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.json.unwrap()["questions_editable"], false);
}

#[tokio::test]
async fn other_teacher_gets_403_for_questions() {
    let app = TestApp::spawn().await;
    let a = teacher_with_assignment(&app, "guru.o1").await;
    let b = teacher_with_assignment(&app, "guru.o2").await;
    let room_id = room(&app, &a.cookie, a.subject_id).await;
    let q = add(&app, &a.cookie, &room_id, question("Soal", 0)).await;
    let qid = q["id"].as_str().unwrap();
    let base = format!("/api/v1/teacher/rooms/{room_id}/questions");
    for req in [
        TestRequest::get(&base),
        TestRequest::post(&base).json(question("Baru", 0)),
        TestRequest::patch(&format!("{base}/{qid}")).json(question("Ubah", 1)),
        TestRequest::delete(&format!("{base}/{qid}")),
        TestRequest::put(&format!("{base}/order")).json(json!({ "question_ids": [qid] })),
    ] {
        let res = app.send(req.session(&b.cookie)).await;
        assert_eq!(res.status, StatusCode::FORBIDDEN, "{:?}", res.json);
        assert_eq!(res.code(), Some("FORBIDDEN"));
    }
    // A room that does not exist at all is still 404.
    let res = app
        .send(
            TestRequest::get(&format!(
                "/api/v1/teacher/rooms/{}/questions",
                Uuid::now_v7()
            ))
            .session(&b.cookie),
        )
        .await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
    assert_eq!(res.message(), Some("Room tidak ditemukan"));
    // Nothing changed for the owner.
    let res = app.send(TestRequest::get(&base).session(&a.cookie)).await;
    assert_eq!(res.json.unwrap()["items"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn preview_never_contains_is_correct() {
    let app = TestApp::spawn().await;
    let t = teacher_with_assignment(&app, "guru.p").await;
    let room_id = room(&app, &t.cookie, t.subject_id).await;
    add(&app, &t.cookie, &room_id, question("Soal 1", 2)).await;
    add(&app, &t.cookie, &room_id, question("Soal 2", 0)).await;

    let res = app
        .send(
            TestRequest::get(&format!("/api/v1/teacher/rooms/{room_id}/preview"))
                .session(&t.cookie),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    let raw = String::from_utf8(res.bytes.clone()).unwrap();
    assert!(
        !raw.contains("is_correct"),
        "kunci bocor di pratinjau: {raw}"
    );
    let body = res.json.unwrap();
    assert_eq!(body["room"]["question_count"], 2);
    assert_eq!(body["room"]["duration_minutes"], 30);
    let qs = body["questions"].as_array().unwrap();
    assert_eq!(qs[0]["number"], 1);
    assert_eq!(qs[1]["number"], 2);
    assert_eq!(qs[0]["body"], "Soal 1");
    assert_eq!(qs[0]["options"].as_array().unwrap().len(), 3);
    assert!(qs[0]["options"][0].get("position").is_none());
    assert_eq!(qs[0]["image_url"], Value::Null);
}
