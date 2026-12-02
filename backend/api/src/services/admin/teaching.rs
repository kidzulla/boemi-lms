//! Teaching assignments (FR-42): one subject at a time, replaced atomically.

use std::collections::{BTreeMap, HashSet};

use boemi_domain::{DomainError, FieldError};
use boemi_infra::repos::{classes, subjects, teaching_assignments as ta, users};
use serde_json::json;
use uuid::Uuid;

use super::{not_found, record};
use crate::{
    error::ApiError,
    routes::admin::teaching::{
        ClassAssignment, ReplaceAssignmentsRequest, SubjectRef, TeacherOption,
        TeachingAssignmentsResponse,
    },
    state::AppState,
};

pub async fn show(
    state: &AppState,
    subject_id: Uuid,
) -> Result<TeachingAssignmentsResponse, ApiError> {
    let subject = subjects::find_ref(&state.pool, subject_id)
        .await?
        .ok_or_else(not_found)?;
    let class_refs = classes::list_active_refs(&state.pool).await?;
    let assignments = ta::list_for_subject(&state.pool, subject_id).await?;
    let teachers = users::list_active_teachers(&state.pool).await?;
    let active_teachers: HashSet<Uuid> = teachers.iter().map(|t| t.id).collect();

    let mut by_class: BTreeMap<Uuid, Vec<Uuid>> = BTreeMap::new();
    for a in assignments {
        // Inactive teachers stay in the table (a room may still reference
        // them) but are hidden from the grid so the UI can offer a replacement.
        if active_teachers.contains(&a.teacher_id) {
            by_class.entry(a.class_id).or_default().push(a.teacher_id);
        }
    }
    let classes = class_refs
        .into_iter()
        .map(|c| {
            let mut teacher_ids = by_class.remove(&c.id).unwrap_or_default();
            teacher_ids.sort();
            ClassAssignment {
                class_id: c.id,
                class_name: c.name,
                academic_year: c.academic_year,
                teacher_ids,
            }
        })
        .collect();
    Ok(TeachingAssignmentsResponse {
        subject: SubjectRef {
            id: subject.id,
            name: subject.name,
        },
        classes,
        teachers: teachers
            .into_iter()
            .map(|t| TeacherOption {
                id: t.id,
                full_name: t.full_name,
                username: t.username,
            })
            .collect(),
    })
}

pub async fn replace(
    state: &AppState,
    actor: Uuid,
    body: ReplaceAssignmentsRequest,
) -> Result<TeachingAssignmentsResponse, ApiError> {
    let subject = subjects::find_ref(&state.pool, body.subject_id)
        .await?
        .ok_or_else(not_found)?;
    if subject.archived_at.is_some() {
        return Err(ApiError::field(
            "subject_id",
            "Mata pelajaran sudah diarsipkan",
        ));
    }
    let active_classes: HashSet<Uuid> = classes::list_active_refs(&state.pool)
        .await?
        .into_iter()
        .map(|c| c.id)
        .collect();
    let wanted_teachers: Vec<Uuid> = body
        .assignments
        .iter()
        .flat_map(|a| a.teacher_ids.iter().copied())
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    let active_teachers: HashSet<Uuid> = users::active_teacher_ids(&state.pool, &wanted_teachers)
        .await?
        .into_iter()
        .collect();

    let mut fields = Vec::new();
    let mut pairs: Vec<(Uuid, Uuid)> = Vec::new();
    for (i, a) in body.assignments.iter().enumerate() {
        if !active_classes.contains(&a.class_id) {
            fields.push(FieldError::new(
                format!("assignments[{i}].class_id"),
                "Kelas tidak aktif atau tidak ada",
            ));
            continue;
        }
        for t in &a.teacher_ids {
            if !active_teachers.contains(t) {
                fields.push(FieldError::new(
                    format!("assignments[{i}].teacher_ids"),
                    "Guru tidak aktif atau tidak ada",
                ));
                break;
            }
            pairs.push((a.class_id, *t));
        }
    }
    if !fields.is_empty() {
        return Err(DomainError::validation(fields).into());
    }
    pairs.sort();
    pairs.dedup();

    let mut tx = state.pool.begin().await?;
    ta::delete_for_subject(&mut *tx, subject.id).await?;
    for (class_id, teacher_id) in &pairs {
        ta::insert(&mut *tx, *teacher_id, subject.id, *class_id).await?;
    }
    record(
        &mut *tx,
        actor,
        "teaching.replaced",
        "subject",
        subject.id,
        json!({ "subject": subject.name, "pairs": pairs.len() }),
    )
    .await?;
    tx.commit().await?;
    show(state, subject.id).await
}
