//! Questions of a draft room (FR-11–FR-13). Every mutation locks the room
//! row (`FOR UPDATE`) scoped to the owner, checks FR-07 (`locked_at`), and
//! keeps `rooms.question_count` in sync.

use std::collections::HashMap;

use boemi_domain::{
    FieldError,
    rooms::{
        OptionInput, QuestionInput, ensure_questions_editable, validate_order, validate_question,
    },
};
use boemi_infra::repos::{ai_generations, questions, rooms};
use serde_json::json;
use sqlx::PgTransaction;
use time::OffsetDateTime;
use uuid::Uuid;

use super::{
    admin::record,
    media,
    rooms::{ensure_owner, missing_or_forbidden, not_found},
};
use crate::{
    error::ApiError,
    routes::teacher::questions::{
        BatchQuestionsRequest, BatchQuestionsResponse, QuestionInputBody, QuestionListResponse,
        QuestionOptionItem, ReorderQuestionsRequest, TeacherQuestion,
    },
    state::AppState,
};

fn to_dto(
    state: &AppState,
    q: questions::QuestionRow,
    options: Vec<questions::OptionRow>,
    now: OffsetDateTime,
) -> TeacherQuestion {
    let (image_url, thumb_url) = media::signed_pair(state, q.image_key.as_deref(), now);
    TeacherQuestion {
        id: q.id,
        position: u32::try_from(q.position).unwrap_or(0),
        body: q.body,
        image_key: q.image_key,
        image_url,
        thumb_url,
        options: options
            .into_iter()
            .map(|o| {
                let (image_url, thumb_url) = media::signed_pair(state, o.image_key.as_deref(), now);
                QuestionOptionItem {
                    id: o.id,
                    position: u32::try_from(o.position).unwrap_or(0),
                    body: o.body,
                    image_key: o.image_key,
                    image_url,
                    thumb_url,
                    is_correct: o.is_correct,
                }
            })
            .collect(),
    }
}

async fn room_owned(
    state: &AppState,
    teacher_id: Uuid,
    room_id: Uuid,
) -> Result<rooms::RoomRow, ApiError> {
    match rooms::find_for_teacher(&state.pool, teacher_id, room_id).await? {
        Some(row) => Ok(row),
        None => Err(missing_or_forbidden(state, room_id).await),
    }
}

fn limits_dto(state: &AppState) -> (u32, u32) {
    (
        u32::try_from(state.room_limits.max_questions).unwrap_or(u32::MAX),
        u32::try_from(state.room_limits.max_options).unwrap_or(u32::MAX),
    )
}

async fn list_items(state: &AppState, room_id: Uuid) -> Result<Vec<TeacherQuestion>, ApiError> {
    let now = OffsetDateTime::now_utc();
    let qs = questions::list_for_room(&state.pool, room_id).await?;
    let mut options: HashMap<Uuid, Vec<questions::OptionRow>> = HashMap::new();
    for o in questions::options_for_room(&state.pool, room_id).await? {
        options.entry(o.question_id).or_default().push(o);
    }
    Ok(qs
        .into_iter()
        .map(|q| {
            let opts = options.remove(&q.id).unwrap_or_default();
            to_dto(state, q, opts, now)
        })
        .collect())
}

pub async fn list(
    state: &AppState,
    teacher_id: Uuid,
    room_id: Uuid,
) -> Result<QuestionListResponse, ApiError> {
    let room = room_owned(state, teacher_id, room_id).await?;
    let (max_questions, max_options) = limits_dto(state);
    Ok(QuestionListResponse {
        items: list_items(state, room_id).await?,
        questions_editable: room.locked_at.is_none(),
        max_questions,
        max_options,
    })
}

async fn get_one(state: &AppState, room_id: Uuid, qid: Uuid) -> Result<TeacherQuestion, ApiError> {
    let q = questions::find(&state.pool, room_id, qid)
        .await?
        .ok_or_else(|| {
            ApiError::with_message(boemi_domain::ErrorCode::NotFound, "Soal tidak ditemukan")
        })?;
    let options = questions::options_for_question(&state.pool, qid).await?;
    Ok(to_dto(state, q, options, OffsetDateTime::now_utc()))
}

/// Locks the room, checks ownership and FR-07.
async fn lock_editable(
    tx: &mut PgTransaction<'_>,
    teacher_id: Uuid,
    room_id: Uuid,
) -> Result<rooms::RoomLock, ApiError> {
    let locked = rooms::lock_room(tx, room_id).await?.ok_or_else(not_found)?;
    ensure_owner(&locked, teacher_id)?;
    ensure_questions_editable(locked.locked_at)?;
    Ok(locked)
}

/// Trims text, validates the domain rules, and checks that every image key
/// came from the upload endpoint.
async fn prepare(state: &AppState, body: &QuestionInputBody) -> Result<(), ApiError> {
    let options: Vec<OptionInput<'_>> = body
        .options
        .iter()
        .map(|o| OptionInput {
            body: o.body.as_deref(),
            image_key: o.image_key.as_deref(),
            is_correct: o.is_correct,
        })
        .collect();
    validate_question(
        &QuestionInput {
            body: &body.body,
            image_key: body.image_key.as_deref(),
            options: &options,
        },
        &state.room_limits,
    )?;
    let mut keys = Vec::new();
    if let Some(k) = &body.image_key {
        keys.push(("image_key".to_owned(), k.clone()));
    }
    for (i, o) in body.options.iter().enumerate() {
        if let Some(k) = &o.image_key {
            keys.push((format!("options[{i}].image_key"), k.clone()));
        }
    }
    media::ensure_question_images_exist(state, &keys).await
}

fn clean(value: &Option<String>) -> Option<String> {
    value
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_owned)
}

async fn insert_options(
    tx: &mut PgTransaction<'_>,
    question_id: Uuid,
    body: &QuestionInputBody,
) -> Result<(), ApiError> {
    for (i, o) in body.options.iter().enumerate() {
        let text = clean(&o.body);
        questions::insert_option(
            &mut **tx,
            &questions::NewOption {
                id: Uuid::now_v7(),
                question_id,
                position: i32::try_from(i + 1).unwrap_or(i32::MAX),
                body: text.as_deref(),
                image_key: o.image_key.as_deref(),
                is_correct: o.is_correct,
            },
        )
        .await?;
    }
    Ok(())
}

pub async fn create(
    state: &AppState,
    teacher_id: Uuid,
    room_id: Uuid,
    body: QuestionInputBody,
) -> Result<TeacherQuestion, ApiError> {
    room_owned(state, teacher_id, room_id).await?;
    prepare(state, &body).await?;
    let now = OffsetDateTime::now_utc();
    let mut tx = state.pool.begin().await?;
    lock_editable(&mut tx, teacher_id, room_id).await?;
    let count = questions::count(&mut *tx, room_id).await?;
    let max = i64::try_from(state.room_limits.max_questions).unwrap_or(i64::MAX);
    if count >= max {
        return Err(boemi_domain::DomainError::validation(vec![FieldError::new(
            "questions",
            format!("Maksimal {max} soal per room"),
        )])
        .into());
    }
    let id = Uuid::now_v7();
    let position = i32::try_from(count + 1).unwrap_or(i32::MAX);
    questions::insert(
        &mut *tx,
        &questions::NewQuestion {
            id,
            room_id,
            position,
            body: body.body.trim(),
            image_key: body.image_key.as_deref(),
        },
    )
    .await?;
    insert_options(&mut tx, id, &body).await?;
    rooms::set_question_count(
        &mut *tx,
        room_id,
        i32::try_from(count + 1).unwrap_or(i32::MAX),
        now,
    )
    .await?;
    record(
        &mut *tx,
        teacher_id,
        "question.created",
        "question",
        id,
        json!({ "room_id": room_id, "position": position }),
    )
    .await?;
    tx.commit().await?;
    get_one(state, room_id, id).await
}

pub const BATCH_EMPTY_MESSAGE: &str = "Pilih minimal satu soal untuk disimpan.";
pub const GENERATION_NOT_SAVABLE_MESSAGE: &str = "Draf ini sudah disimpan atau tidak berlaku lagi.";

fn too_many_questions(max: i64) -> ApiError {
    ApiError::field("questions", format!("Maksimal {max} soal per room"))
}

/// `POST /teacher/rooms/{id}/questions/batch` (S18, FR-95, FR-96, FR-98):
/// every question is validated like a single one, then all of them are added
/// at the end of the room in one transaction. Nothing is saved when one
/// question is invalid, the room is locked, or the room limit would be
/// passed. With `generation_id` the request is marked as saved, once.
pub async fn create_batch(
    state: &AppState,
    teacher_id: Uuid,
    room_id: Uuid,
    body: BatchQuestionsRequest,
) -> Result<BatchQuestionsResponse, ApiError> {
    room_owned(state, teacher_id, room_id).await?;
    let max = i64::try_from(state.room_limits.max_questions).unwrap_or(i64::MAX);
    let added = i64::try_from(body.questions.len()).unwrap_or(i64::MAX);
    if added == 0 {
        return Err(ApiError::field("questions", BATCH_EMPTY_MESSAGE));
    }
    if added > max {
        return Err(too_many_questions(max));
    }
    let mut fields = Vec::new();
    for (index, question) in body.questions.iter().enumerate() {
        match prepare(state, question).await {
            Ok(()) => {}
            Err(error) if error.code == boemi_domain::ErrorCode::ValidationError => {
                fields.extend(error.fields.into_iter().map(|field| {
                    FieldError::new(format!("questions[{index}].{}", field.field), field.message)
                }));
            }
            Err(error) => return Err(error),
        }
    }
    if !fields.is_empty() {
        return Err(boemi_domain::DomainError::validation(fields).into());
    }

    let now = OffsetDateTime::now_utc();
    let mut tx = state.pool.begin().await?;
    lock_editable(&mut tx, teacher_id, room_id).await?;
    let count = questions::count(&mut *tx, room_id).await?;
    if count + added > max {
        return Err(too_many_questions(max));
    }
    let generation = match body.generation_id {
        Some(generation_id) => {
            let lock = ai_generations::lock_for_save(&mut tx, generation_id)
                .await?
                .filter(|g| {
                    g.teacher_id == teacher_id
                        && g.room_id == room_id
                        && g.status == "succeeded"
                        && g.saved_count == 0
                })
                .ok_or_else(|| ApiError::field("generation_id", GENERATION_NOT_SAVABLE_MESSAGE))?;
            Some((generation_id, lock))
        }
        None => None,
    };

    let mut ids = Vec::with_capacity(body.questions.len());
    for (index, question) in body.questions.iter().enumerate() {
        let id = Uuid::now_v7();
        let offset = i64::try_from(index).unwrap_or(i64::MAX);
        questions::insert(
            &mut *tx,
            &questions::NewQuestion {
                id,
                room_id,
                position: i32::try_from(count + offset + 1).unwrap_or(i32::MAX),
                body: question.body.trim(),
                image_key: question.image_key.as_deref(),
            },
        )
        .await?;
        insert_options(&mut tx, id, question).await?;
        ids.push(id);
    }
    let total = i32::try_from(count + added).unwrap_or(i32::MAX);
    rooms::set_question_count(&mut *tx, room_id, total, now).await?;
    let saved = i32::try_from(added).unwrap_or(i32::MAX);
    if let Some((generation_id, _)) = &generation {
        ai_generations::mark_saved(&mut *tx, *generation_id, saved).await?;
    }
    // FR-96: where the questions came from stays in the audit log only.
    record(
        &mut *tx,
        teacher_id,
        "room.questions_batch_added",
        "room",
        room_id,
        json!({
            "count": added,
            "first_position": count + 1,
            "generation_id": generation.as_ref().map(|(id, _)| id),
            "provider": generation.as_ref().map(|(_, g)| g.provider.as_str()),
            "model": generation.as_ref().map(|(_, g)| g.model.as_str()),
            "prompt_version": generation.as_ref().map(|(_, g)| g.prompt_version.as_str()),
        }),
    )
    .await?;
    tx.commit().await?;

    let mut saved_questions = Vec::with_capacity(ids.len());
    for id in ids {
        saved_questions.push(get_one(state, room_id, id).await?);
    }
    Ok(BatchQuestionsResponse {
        questions: saved_questions,
        question_count: u32::try_from(total).unwrap_or(0),
    })
}

pub async fn update(
    state: &AppState,
    teacher_id: Uuid,
    room_id: Uuid,
    qid: Uuid,
    body: QuestionInputBody,
) -> Result<TeacherQuestion, ApiError> {
    room_owned(state, teacher_id, room_id).await?;
    prepare(state, &body).await?;
    let now = OffsetDateTime::now_utc();
    let mut tx = state.pool.begin().await?;
    lock_editable(&mut tx, teacher_id, room_id).await?;
    questions::find(&mut *tx, room_id, qid)
        .await?
        .ok_or_else(|| {
            ApiError::with_message(boemi_domain::ErrorCode::NotFound, "Soal tidak ditemukan")
        })?;
    questions::update(&mut *tx, qid, body.body.trim(), body.image_key.as_deref()).await?;
    questions::delete_options(&mut *tx, qid).await?;
    insert_options(&mut tx, qid, &body).await?;
    rooms::touch(&mut *tx, room_id, now).await?;
    record(
        &mut *tx,
        teacher_id,
        "question.updated",
        "question",
        qid,
        json!({ "room_id": room_id }),
    )
    .await?;
    tx.commit().await?;
    get_one(state, room_id, qid).await
}

pub async fn delete(
    state: &AppState,
    teacher_id: Uuid,
    room_id: Uuid,
    qid: Uuid,
) -> Result<(), ApiError> {
    room_owned(state, teacher_id, room_id).await?;
    let now = OffsetDateTime::now_utc();
    let mut tx = state.pool.begin().await?;
    lock_editable(&mut tx, teacher_id, room_id).await?;
    questions::find(&mut *tx, room_id, qid)
        .await?
        .ok_or_else(|| {
            ApiError::with_message(boemi_domain::ErrorCode::NotFound, "Soal tidak ditemukan")
        })?;
    questions::delete(&mut *tx, qid).await?;
    questions::renumber(&mut *tx, room_id).await?;
    let count = questions::count(&mut *tx, room_id).await?;
    rooms::set_question_count(
        &mut *tx,
        room_id,
        i32::try_from(count).unwrap_or(i32::MAX),
        now,
    )
    .await?;
    record(
        &mut *tx,
        teacher_id,
        "question.deleted",
        "question",
        qid,
        json!({ "room_id": room_id }),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

pub async fn reorder(
    state: &AppState,
    teacher_id: Uuid,
    room_id: Uuid,
    body: ReorderQuestionsRequest,
) -> Result<QuestionListResponse, ApiError> {
    room_owned(state, teacher_id, room_id).await?;
    let now = OffsetDateTime::now_utc();
    let mut tx = state.pool.begin().await?;
    lock_editable(&mut tx, teacher_id, room_id).await?;
    let current = questions::ids_for_room(&mut *tx, room_id).await?;
    validate_order(&current, &body.question_ids)?;
    questions::reorder(&mut *tx, room_id, &body.question_ids).await?;
    rooms::touch(&mut *tx, room_id, now).await?;
    record(
        &mut *tx,
        teacher_id,
        "questions.reordered",
        "room",
        room_id,
        json!({ "question_ids": body.question_ids }),
    )
    .await?;
    tx.commit().await?;
    list(state, teacher_id, room_id).await
}
