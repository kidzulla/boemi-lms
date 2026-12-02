//! Dashboard numbers (FR-41) and the "Persiapan sekolah" checklist.

use boemi_domain::auth::Role;
use boemi_infra::repos::{classes, rooms, school_profile, subjects, users};

use crate::{
    error::ApiError,
    routes::admin::summary::{SetupChecklist, SummaryResponse},
    services::branding::DEFAULT_PRIMARY_COLOR,
    state::AppState,
};

/// "Profil dan tampilan" counts as done once anything beyond the setup
/// wizard's name has been filled in.
pub fn profile_customized(p: &school_profile::SchoolProfile) -> bool {
    p.logo_key.is_some()
        || p.login_bg_key.is_some()
        || p.npsn.is_some()
        || p.address.is_some()
        || p.phone.is_some()
        || p.email.is_some()
        || p.headmaster_name.is_some()
        || p.login_welcome_text.is_some()
        || p.primary_color != DEFAULT_PRIMARY_COLOR
}

pub async fn get(state: &AppState) -> Result<SummaryResponse, ApiError> {
    let pool = &state.pool;
    let teachers = users::account_counts(pool, Role::Teacher, None, None).await?;
    let students = users::account_counts(pool, Role::Student, None, None).await?;
    let proctors = users::account_counts(pool, Role::Proctor, None, None).await?;
    let class_counts = classes::status_counts(pool, None).await?;
    let subjects_active = subjects::count_active(pool).await?;
    let active_rooms = rooms::count_active(pool).await?;
    let students_in_progress = rooms::count_students_in_progress(pool).await?;
    let classes_without_assignment = classes::count_without_assignment(pool).await?;
    let profile_done = school_profile::find(pool)
        .await?
        .is_some_and(|p| profile_customized(&p));
    Ok(SummaryResponse {
        teachers_active: teachers.active,
        teachers_inactive: teachers.inactive,
        students_active: students.active,
        students_inactive: students.inactive,
        active_proctors: proctors.active,
        classes_active: class_counts.active,
        classes_archived: class_counts.archived,
        subjects_active,
        active_rooms,
        students_in_progress,
        checklist: SetupChecklist {
            profile_done,
            classes_without_assignment,
        },
    })
}
