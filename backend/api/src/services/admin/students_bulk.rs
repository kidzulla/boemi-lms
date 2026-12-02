//! Bulk student import and bulk update (`docs/TRD.md` 6.12, S14).
//!
//! Both flows collect every problem of every row first. A dry run reports
//! them and writes nothing; a saving request with any problem is rejected as
//! a whole (`422`, fields named `items[<index>].<field>`). The server never
//! generates or returns passwords (ADR-12, ADR-17).

use std::collections::{HashMap, HashSet};

use boemi_domain::{
    DomainError, FieldError,
    admin::normalize_nisn,
    admin_bulk::{
        BULK_UPDATE_MAX, DUPLICATE_NISN_MESSAGE, IMPORT_MAX_COMMIT, IMPORT_MAX_DRY_RUN, ImportRow,
        RowError, UpdateRow, check_import_rows, check_row_count, check_update_rows,
        duplicate_indexes,
    },
    auth::{AccountStatus, Role},
};
use boemi_infra::repos::{
    classes,
    users::{self, StudentKeyRow},
};
use serde_json::json;
use uuid::Uuid;

use super::{
    NISN_TAKEN_MESSAGE, USERNAME_TAKEN_MESSAGE, map_user_unique, record,
    students::CLASS_INVALID_MESSAGE,
};
use crate::{
    error::ApiError,
    routes::admin::students::{
        BulkRowError, StudentBulkResponse, StudentBulkUpdateRequest, StudentImportRequest,
    },
    state::AppState,
};

pub const STUDENT_NOT_FOUND_MESSAGE: &str = "Siswa dengan username ini tidak ditemukan.";

fn ensure_row_count(len: usize, max: usize) -> Result<(), ApiError> {
    check_row_count(len, max).map_err(|m| ApiError::field("items", m))
}

fn response(dry_run: bool, ids: Vec<Uuid>, mut errors: Vec<RowError>) -> StudentBulkResponse {
    errors.sort_by_key(|e| e.index);
    StudentBulkResponse {
        dry_run,
        saved: u32::try_from(ids.len()).unwrap_or(u32::MAX),
        ids,
        errors: errors
            .into_iter()
            .map(|e| BulkRowError {
                index: u32::try_from(e.index).unwrap_or(u32::MAX),
                field: e.field.to_owned(),
                message: e.message,
            })
            .collect(),
    }
}

fn reject(mut errors: Vec<RowError>) -> ApiError {
    errors.sort_by_key(|e| e.index);
    DomainError::validation(
        errors
            .into_iter()
            .map(|e| FieldError::new(format!("items[{}].{}", e.index, e.field), e.message))
            .collect(),
    )
    .into()
}

fn distinct<T: Clone + Eq + std::hash::Hash>(values: impl IntoIterator<Item = T>) -> Vec<T> {
    values
        .into_iter()
        .collect::<HashSet<_>>()
        .into_iter()
        .collect()
}

struct NewRow {
    full_name: String,
    nisn: Option<String>,
    username: String,
    class_id: Uuid,
    password: String,
}

/// `POST /admin/students/import`.
pub async fn import(
    state: &AppState,
    actor: Uuid,
    body: StudentImportRequest,
) -> Result<StudentBulkResponse, ApiError> {
    let max = if body.dry_run {
        IMPORT_MAX_DRY_RUN
    } else {
        IMPORT_MAX_COMMIT
    };
    ensure_row_count(body.items.len(), max)?;

    let rows: Vec<NewRow> = body
        .items
        .into_iter()
        .map(|item| NewRow {
            full_name: item.full_name.trim().to_owned(),
            nisn: item.nisn.as_deref().and_then(normalize_nisn),
            username: item.username.trim().to_owned(),
            class_id: item.class_id,
            password: item.password,
        })
        .collect();

    let checked: Vec<ImportRow<'_>> = rows
        .iter()
        .map(|r| ImportRow {
            full_name: &r.full_name,
            nisn: r.nisn.as_deref(),
            username: &r.username,
            password: &r.password,
        })
        .collect();
    let mut errors = check_import_rows(&checked);

    let usernames = distinct(rows.iter().map(|r| r.username.to_lowercase()));
    let taken: HashSet<String> = users::taken_usernames(&state.pool, &usernames)
        .await?
        .into_iter()
        .collect();
    let nisns = distinct(rows.iter().filter_map(|r| r.nisn.clone()));
    let held: HashSet<String> = users::active_student_nisn_holders(&state.pool, &nisns)
        .await?
        .into_iter()
        .map(|h| h.nisn)
        .collect();
    let class_ids = distinct(rows.iter().map(|r| r.class_id));
    let active_classes: HashSet<Uuid> = classes::active_ids(&state.pool, &class_ids)
        .await?
        .into_iter()
        .collect();

    for (index, row) in rows.iter().enumerate() {
        if taken.contains(&row.username.to_lowercase()) {
            errors.push(RowError::new(index, "username", USERNAME_TAKEN_MESSAGE));
        }
        if row.nisn.as_ref().is_some_and(|n| held.contains(n)) {
            errors.push(RowError::new(index, "nisn", NISN_TAKEN_MESSAGE));
        }
        if !active_classes.contains(&row.class_id) {
            errors.push(RowError::new(index, "class_id", CLASS_INVALID_MESSAGE));
        }
    }

    if body.dry_run {
        return Ok(response(true, Vec::new(), errors));
    }
    if !errors.is_empty() {
        return Err(reject(errors));
    }

    // One hash at a time: an import must not crowd out student logins that
    // share the same Argon2 permits.
    let mut hashes = Vec::with_capacity(rows.len());
    for row in &rows {
        hashes.push(state.hasher.hash(&row.password).await?);
    }

    let mut tx = state.pool.begin().await?;
    let mut ids = Vec::with_capacity(rows.len());
    for (row, hash) in rows.iter().zip(&hashes) {
        let id = Uuid::now_v7();
        users::insert(
            &mut *tx,
            &users::NewUser {
                id,
                role: Role::Student,
                username: &row.username,
                password_hash: hash,
                full_name: &row.full_name,
                nisn: row.nisn.as_deref(),
                class_id: Some(row.class_id),
                status: AccountStatus::Active,
            },
        )
        .await
        .map_err(map_user_unique)?;
        record(
            &mut *tx,
            actor,
            "student.created",
            "user",
            id,
            json!({ "username": row.username, "full_name": row.full_name, "nisn": row.nisn,
                    "class_id": row.class_id, "source": "bulk-import",
                    "import_id": body.import_id }),
        )
        .await?;
        ids.push(id);
    }
    tx.commit().await?;
    Ok(response(false, ids, Vec::new()))
}

/// What a request row asks for; `nisn` is `None` = keep, `Some(None)` = clear.
struct ChangeRow {
    key: String,
    full_name: Option<String>,
    nisn: Option<Option<String>>,
    class_id: Option<Uuid>,
}

/// A request row matched to its student, with the values it ends up with.
struct Plan {
    index: usize,
    current: StudentKeyRow,
    full_name: String,
    nisn: Option<String>,
    class_id: Option<Uuid>,
}

impl Plan {
    fn nisn_changed(&self) -> bool {
        self.nisn != self.current.nisn
    }

    fn changed(&self) -> bool {
        self.full_name != self.current.full_name
            || self.nisn_changed()
            || self.class_id != self.current.class_id
    }

    /// NISN this student holds afterwards, as far as uniqueness cares
    /// (inactive students are outside the unique index, ADR-14).
    fn final_active_nisn(&self) -> Option<String> {
        if self.current.active {
            self.nisn.clone()
        } else {
            None
        }
    }
}

/// `POST /admin/students/bulk-update`: name, NISN and class of existing
/// students, matched by username. Usernames and passwords are never touched.
pub async fn bulk_update(
    state: &AppState,
    actor: Uuid,
    body: StudentBulkUpdateRequest,
) -> Result<StudentBulkResponse, ApiError> {
    ensure_row_count(body.items.len(), BULK_UPDATE_MAX)?;

    let rows: Vec<ChangeRow> = body
        .items
        .into_iter()
        .map(|item| ChangeRow {
            key: item.username.trim().to_lowercase(),
            full_name: item.full_name.map(|s| s.trim().to_owned()),
            nisn: item.nisn.map(|s| normalize_nisn(&s)),
            class_id: item.class_id,
        })
        .collect();

    let checked: Vec<UpdateRow<'_>> = rows
        .iter()
        .map(|r| UpdateRow {
            username: &r.key,
            full_name: r.full_name.as_deref(),
            nisn: r.nisn.as_ref().and_then(|n| n.as_deref()),
        })
        .collect();
    let mut errors = check_update_rows(&checked);

    let keys = distinct(rows.iter().map(|r| r.key.clone()).filter(|k| !k.is_empty()));
    let found: HashMap<String, StudentKeyRow> = users::students_by_usernames(&state.pool, &keys)
        .await?
        .into_iter()
        .map(|s| (s.username_key.clone(), s))
        .collect();

    let mut plans = Vec::with_capacity(rows.len());
    for (index, row) in rows.iter().enumerate() {
        if row.key.is_empty() {
            continue; // already reported as "Wajib diisi"
        }
        let Some(current) = found.get(&row.key) else {
            errors.push(RowError::new(index, "username", STUDENT_NOT_FOUND_MESSAGE));
            continue;
        };
        plans.push(Plan {
            index,
            full_name: row
                .full_name
                .clone()
                .unwrap_or_else(|| current.full_name.clone()),
            nisn: match &row.nisn {
                Some(value) => value.clone(),
                None => current.nisn.clone(),
            },
            class_id: row.class_id.or(current.class_id),
            current: current.clone(),
        });
    }

    // A class only has to be active when the student moves into it.
    let new_classes = distinct(
        plans
            .iter()
            .filter(|p| p.class_id != p.current.class_id)
            .filter_map(|p| p.class_id),
    );
    let active_classes: HashSet<Uuid> = classes::active_ids(&state.pool, &new_classes)
        .await?
        .into_iter()
        .collect();
    for plan in &plans {
        if plan.class_id != plan.current.class_id
            && !plan.class_id.is_some_and(|c| active_classes.contains(&c))
        {
            errors.push(RowError::new(plan.index, "class_id", CLASS_INVALID_MESSAGE));
        }
    }

    // NISN uniqueness is judged on the final state and only among active
    // students (ADR-14), so two rows may swap NISNs in one request.
    for position in duplicate_indexes(plans.iter().map(Plan::final_active_nisn)) {
        if let Some(plan) = plans.get(position) {
            errors.push(RowError::new(plan.index, "nisn", DUPLICATE_NISN_MESSAGE));
        }
    }
    let batch_ids: HashSet<Uuid> = plans.iter().map(|p| p.current.id).collect();
    let wanted = distinct(
        plans
            .iter()
            .filter(|p| p.nisn_changed())
            .filter_map(Plan::final_active_nisn),
    );
    let outside_holders: HashSet<String> = users::active_student_nisn_holders(&state.pool, &wanted)
        .await?
        .into_iter()
        .filter(|h| !batch_ids.contains(&h.id))
        .map(|h| h.nisn)
        .collect();
    for plan in plans.iter().filter(|p| p.nisn_changed()) {
        if plan
            .final_active_nisn()
            .is_some_and(|n| outside_holders.contains(&n))
        {
            errors.push(RowError::new(plan.index, "nisn", NISN_TAKEN_MESSAGE));
        }
    }

    if body.dry_run {
        return Ok(response(true, Vec::new(), errors));
    }
    if !errors.is_empty() {
        return Err(reject(errors));
    }

    let changed: Vec<&Plan> = plans.iter().filter(|p| p.changed()).collect();
    let mut tx = state.pool.begin().await?;
    let releasing: Vec<Uuid> = changed
        .iter()
        .filter(|p| p.nisn_changed() && p.current.nisn.is_some())
        .map(|p| p.current.id)
        .collect();
    if !releasing.is_empty() {
        users::clear_nisn(&mut *tx, &releasing).await?;
    }
    for plan in &changed {
        let current = &plan.current;
        users::update_account(
            &mut *tx,
            current.id,
            &plan.full_name,
            &current.username,
            plan.nisn.as_deref(),
            plan.class_id,
        )
        .await
        .map_err(map_user_unique)?;
        record(
            &mut *tx,
            actor,
            "student.updated",
            "user",
            current.id,
            json!({ "from": { "username": current.username, "full_name": current.full_name,
                              "nisn": current.nisn, "class_id": current.class_id },
                    "to": { "username": current.username, "full_name": plan.full_name,
                            "nisn": plan.nisn, "class_id": plan.class_id },
                    "source": "bulk-update", "import_id": body.import_id }),
        )
        .await?;
    }
    tx.commit().await?;
    for plan in &changed {
        state.sessions.invalidate_user(plan.current.id).await;
    }
    Ok(response(
        false,
        changed.iter().map(|p| p.current.id).collect(),
        Vec::new(),
    ))
}
