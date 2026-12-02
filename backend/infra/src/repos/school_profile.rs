//! `school_profile` singleton (ADR-08, ADR-10). The row's existence means
//! the first-run wizard has completed.

use sqlx::{PgExecutor, PgTransaction};
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchoolProfile {
    pub name: String,
    pub npsn: Option<String>,
    pub address: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub headmaster_name: Option<String>,
    pub logo_key: Option<String>,
    pub primary_color: String,
    pub login_bg_key: Option<String>,
    pub login_welcome_text: Option<String>,
    pub updated_at: OffsetDateTime,
}

pub async fn find(exec: impl PgExecutor<'_>) -> Result<Option<SchoolProfile>, sqlx::Error> {
    sqlx::query_as!(
        SchoolProfile,
        r#"SELECT name, npsn, address, phone, email, headmaster_name, logo_key,
                  primary_color::text AS "primary_color!", login_bg_key, login_welcome_text, updated_at
           FROM school_profile WHERE id = 1"#
    )
    .fetch_optional(exec)
    .await
}

pub async fn exists(exec: impl PgExecutor<'_>) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar!(r#"SELECT EXISTS (SELECT 1 FROM school_profile WHERE id = 1) AS "exists!""#)
        .fetch_one(exec)
        .await
}

/// Serialises concurrent setup attempts: the second one waits here and then
/// sees the row created by the first (`docs/TRD.md` 6.10).
pub async fn lock_for_setup(tx: &mut PgTransaction<'_>) -> Result<(), sqlx::Error> {
    sqlx::query!("LOCK TABLE school_profile IN EXCLUSIVE MODE")
        .execute(&mut **tx)
        .await?;
    Ok(())
}

pub async fn insert_initial(
    exec: impl PgExecutor<'_>,
    name: &str,
    updated_by: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO school_profile (id, name, updated_by) VALUES (1, $1, $2)",
        name,
        updated_by,
    )
    .execute(exec)
    .await?;
    Ok(())
}

#[derive(Debug, Clone, Copy)]
pub struct ProfileUpdate<'a> {
    pub name: &'a str,
    pub npsn: Option<&'a str>,
    pub address: Option<&'a str>,
    pub phone: Option<&'a str>,
    pub email: Option<&'a str>,
    pub headmaster_name: Option<&'a str>,
    pub primary_color: &'a str,
    pub login_welcome_text: Option<&'a str>,
}

pub async fn update_profile(
    exec: impl PgExecutor<'_>,
    input: &ProfileUpdate<'_>,
    updated_by: Uuid,
    now: OffsetDateTime,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        r#"UPDATE school_profile
           SET name = $1, npsn = $2, address = $3, phone = $4, email = $5, headmaster_name = $6,
               primary_color = $7, login_welcome_text = $8, updated_by = $9, updated_at = $10
           WHERE id = 1"#,
        input.name,
        input.npsn,
        input.address,
        input.phone,
        input.email,
        input.headmaster_name,
        input.primary_color,
        input.login_welcome_text,
        updated_by,
        now,
    )
    .execute(exec)
    .await?;
    Ok(())
}

pub async fn set_logo_key(
    exec: impl PgExecutor<'_>,
    key: Option<&str>,
    updated_by: Uuid,
    now: OffsetDateTime,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE school_profile SET logo_key = $1, updated_by = $2, updated_at = $3 WHERE id = 1",
        key,
        updated_by,
        now,
    )
    .execute(exec)
    .await?;
    Ok(())
}

pub async fn set_login_bg_key(
    exec: impl PgExecutor<'_>,
    key: Option<&str>,
    updated_by: Uuid,
    now: OffsetDateTime,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE school_profile SET login_bg_key = $1, updated_by = $2, updated_at = $3 WHERE id = 1",
        key,
        updated_by,
        now,
    )
    .execute(exec)
    .await?;
    Ok(())
}
