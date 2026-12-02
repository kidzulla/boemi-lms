//! `users` table.

use boemi_domain::auth::{AccountStatus, LockoutState, Role};
use sqlx::PgExecutor;
use time::OffsetDateTime;
use uuid::Uuid;

use super::decode_error;

#[derive(Debug, Clone)]
pub struct UserRecord {
    pub id: Uuid,
    pub role: Role,
    pub username: String,
    pub password_hash: String,
    pub full_name: String,
    pub nisn: Option<String>,
    pub class_id: Option<Uuid>,
    pub status: AccountStatus,
    pub lockout: LockoutState,
    pub last_login_at: Option<OffsetDateTime>,
}

#[derive(Debug, Clone)]
pub struct NewUser<'a> {
    pub id: Uuid,
    pub role: Role,
    pub username: &'a str,
    pub password_hash: &'a str,
    pub full_name: &'a str,
    pub nisn: Option<&'a str>,
    pub class_id: Option<Uuid>,
    pub status: AccountStatus,
}

struct Row {
    id: Uuid,
    role: String,
    username: String,
    password_hash: String,
    full_name: String,
    nisn: Option<String>,
    class_id: Option<Uuid>,
    status: String,
    failed_login_count: i32,
    locked_until: Option<OffsetDateTime>,
    last_login_at: Option<OffsetDateTime>,
}

impl TryFrom<Row> for UserRecord {
    type Error = sqlx::Error;

    fn try_from(r: Row) -> Result<Self, Self::Error> {
        Ok(Self {
            id: r.id,
            role: r
                .role
                .parse()
                .map_err(|e: boemi_domain::auth::role::UnknownRole| decode_error(e.to_string()))?,
            username: r.username,
            password_hash: r.password_hash,
            full_name: r.full_name,
            nisn: r.nisn,
            class_id: r.class_id,
            status: r
                .status
                .parse()
                .map_err(|e: boemi_domain::auth::role::UnknownStatus| {
                    decode_error(e.to_string())
                })?,
            lockout: LockoutState::new(
                u32::try_from(r.failed_login_count).unwrap_or(0),
                r.locked_until,
            ),
            last_login_at: r.last_login_at,
        })
    }
}

/// Case-insensitive lookup (`username` is `citext`).
pub async fn find_by_username(
    exec: impl PgExecutor<'_>,
    username: &str,
) -> Result<Option<UserRecord>, sqlx::Error> {
    let row = sqlx::query_as!(
        Row,
        r#"SELECT id, role::text AS "role!", username::text AS "username!", password_hash,
                  full_name, nisn, class_id, status::text AS "status!",
                  failed_login_count, locked_until, last_login_at
           FROM users WHERE username = ($1::text)::citext"#,
        username
    )
    .fetch_optional(exec)
    .await?;
    row.map(UserRecord::try_from).transpose()
}

/// Which of `usernames` already belong to an account of any role, returned
/// lowercased (bulk import, `docs/TRD.md` 6.12).
pub async fn taken_usernames(
    exec: impl PgExecutor<'_>,
    usernames: &[String],
) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT lower(username::text) AS "username!"
           FROM users WHERE username = ANY(($1::text[])::citext[])"#,
        usernames
    )
    .fetch_all(exec)
    .await
}

/// An active student holding one of the NISNs asked about.
#[derive(Debug, Clone)]
pub struct NisnHolder {
    pub id: Uuid,
    pub nisn: String,
}

/// Active students holding any of `nisns` (uniqueness scope of ADR-14).
pub async fn active_student_nisn_holders(
    exec: impl PgExecutor<'_>,
    nisns: &[String],
) -> Result<Vec<NisnHolder>, sqlx::Error> {
    sqlx::query_as!(
        NisnHolder,
        r#"SELECT id, nisn AS "nisn!" FROM users
           WHERE role = 'student' AND status = 'active' AND nisn = ANY($1)"#,
        nisns
    )
    .fetch_all(exec)
    .await
}

/// A student looked up by username for a bulk update. `username_key` is the
/// lowercased username used to match request rows.
#[derive(Debug, Clone)]
pub struct StudentKeyRow {
    pub id: Uuid,
    pub username_key: String,
    pub username: String,
    pub full_name: String,
    pub nisn: Option<String>,
    pub class_id: Option<Uuid>,
    pub active: bool,
}

/// Students (active or inactive) whose username is in `usernames`.
pub async fn students_by_usernames(
    exec: impl PgExecutor<'_>,
    usernames: &[String],
) -> Result<Vec<StudentKeyRow>, sqlx::Error> {
    sqlx::query_as!(
        StudentKeyRow,
        r#"SELECT id, lower(username::text) AS "username_key!", username::text AS "username!",
                  full_name, nisn, class_id, (status = 'active') AS "active!"
           FROM users
           WHERE role = 'student' AND username = ANY(($1::text[])::citext[])"#,
        usernames
    )
    .fetch_all(exec)
    .await
}

/// Clears the NISN of `ids` so a bulk update can hand NISNs from one student
/// to another inside one transaction without tripping the unique index.
pub async fn clear_nisn(exec: impl PgExecutor<'_>, ids: &[Uuid]) -> Result<(), sqlx::Error> {
    sqlx::query!("UPDATE users SET nisn = NULL WHERE id = ANY($1)", ids)
        .execute(exec)
        .await?;
    Ok(())
}

/// The single super admin (ADR-11), if setup has run.
pub async fn find_super_admin(
    exec: impl PgExecutor<'_>,
) -> Result<Option<UserRecord>, sqlx::Error> {
    let row = sqlx::query_as!(
        Row,
        r#"SELECT id, role::text AS "role!", username::text AS "username!", password_hash,
                  full_name, nisn, class_id, status::text AS "status!",
                  failed_login_count, locked_until, last_login_at
           FROM users WHERE role = 'super_admin'"#
    )
    .fetch_optional(exec)
    .await?;
    row.map(UserRecord::try_from).transpose()
}

pub async fn insert(exec: impl PgExecutor<'_>, user: &NewUser<'_>) -> Result<(), sqlx::Error> {
    sqlx::query!(
        r#"INSERT INTO users (id, role, username, password_hash, full_name, nisn, class_id, status)
           VALUES ($1, ($2::text)::user_role, ($3::text)::citext, $4, $5, $6, $7, ($8::text)::account_status)"#,
        user.id,
        user.role.as_str(),
        user.username,
        user.password_hash,
        user.full_name,
        user.nisn,
        user.class_id,
        user.status.as_str(),
    )
    .execute(exec)
    .await?;
    Ok(())
}

/// Persists the lockout counters after a wrong password.
pub async fn record_login_failure(
    exec: impl PgExecutor<'_>,
    user_id: Uuid,
    lockout: LockoutState,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE users SET failed_login_count = $2, locked_until = $3 WHERE id = $1",
        user_id,
        i32::try_from(lockout.failed_count).unwrap_or(i32::MAX),
        lockout.locked_until,
    )
    .execute(exec)
    .await?;
    Ok(())
}

/// Clears the lockout counters and stamps `last_login_at`.
pub async fn record_login_success(
    exec: impl PgExecutor<'_>,
    user_id: Uuid,
    now: OffsetDateTime,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE users SET failed_login_count = 0, locked_until = NULL, last_login_at = $2 WHERE id = $1",
        user_id,
        now,
    )
    .execute(exec)
    .await?;
    Ok(())
}

/// New password hash, lockout cleared; optionally a new username.
pub async fn reset_credentials(
    exec: impl PgExecutor<'_>,
    user_id: Uuid,
    password_hash: &str,
    new_username: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        r#"UPDATE users
           SET password_hash = $2,
               username = COALESCE(($3::text)::citext, username),
               failed_login_count = 0,
               locked_until = NULL
           WHERE id = $1"#,
        user_id,
        password_hash,
        new_username,
    )
    .execute(exec)
    .await?;
    Ok(())
}

// ---------------------------------------------------------------------------
// S2: account administration (FR-43–FR-47)

/// Filter on `status`: active, inactive, or all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusScope {
    Active,
    Inactive,
    All,
}

impl StatusScope {
    fn code(self) -> i32 {
        match self {
            Self::Active => 0,
            Self::Inactive => 1,
            Self::All => 2,
        }
    }
}

/// One account row for the admin tables, with the class joined for students.
#[derive(Debug, Clone)]
pub struct AccountRow {
    pub id: Uuid,
    pub full_name: String,
    pub username: String,
    pub nisn: Option<String>,
    pub class_id: Option<Uuid>,
    pub class_name: Option<String>,
    pub academic_year: Option<String>,
    pub status: AccountStatus,
    pub created_at: OffsetDateTime,
    pub last_login_at: Option<OffsetDateTime>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct AccountCounts {
    pub active: i64,
    pub inactive: i64,
}

#[derive(Debug, Clone, Copy)]
pub struct AccountQuery<'a> {
    pub role: Role,
    pub scope: StatusScope,
    pub class_id: Option<Uuid>,
    /// Matches full name, username, or NISN (ILIKE).
    pub q: Option<&'a str>,
    pub id: Option<Uuid>,
    pub limit: i64,
    pub offset: i64,
}

pub async fn select_accounts(
    exec: impl PgExecutor<'_>,
    query: AccountQuery<'_>,
) -> Result<Vec<AccountRow>, sqlx::Error> {
    let pattern = query.q.map(super::classes::like_pattern);
    let rows = sqlx::query!(
        r#"SELECT u.id, u.full_name, u.username::text AS "username!", u.nisn, u.class_id,
                  c.name AS "class_name?", c.academic_year AS "academic_year?",
                  u.status::text AS "status!", u.created_at, u.last_login_at
           FROM users u
           LEFT JOIN classes c ON c.id = u.class_id
           WHERE u.role = ($1::text)::user_role
             AND ($2::int = 2 OR ($2::int = 0 AND u.status = 'active') OR ($2::int = 1 AND u.status = 'inactive'))
             AND ($3::uuid IS NULL OR u.class_id = $3)
             AND ($4::text IS NULL OR u.full_name ILIKE $4 ESCAPE '\'
                  OR u.username::text ILIKE $4 ESCAPE '\' OR u.nisn ILIKE $4 ESCAPE '\')
             AND ($5::uuid IS NULL OR u.id = $5)
           ORDER BY u.full_name ASC, u.created_at ASC
           LIMIT $6 OFFSET $7"#,
        query.role.as_str(),
        query.scope.code(),
        query.class_id,
        pattern.as_deref(),
        query.id,
        query.limit,
        query.offset,
    )
    .fetch_all(exec)
    .await?;
    rows.into_iter()
        .map(|r| {
            Ok(AccountRow {
                id: r.id,
                full_name: r.full_name,
                username: r.username,
                nisn: r.nisn,
                class_id: r.class_id,
                class_name: r.class_name,
                academic_year: r.academic_year,
                status: r
                    .status
                    .parse::<AccountStatus>()
                    .map_err(|e| decode_error(e.to_string()))?,
                created_at: r.created_at,
                last_login_at: r.last_login_at,
            })
        })
        .collect()
}

pub async fn find_account(
    exec: impl PgExecutor<'_>,
    role: Role,
    id: Uuid,
) -> Result<Option<AccountRow>, sqlx::Error> {
    let rows = select_accounts(
        exec,
        AccountQuery {
            role,
            scope: StatusScope::All,
            class_id: None,
            q: None,
            id: Some(id),
            limit: 1,
            offset: 0,
        },
    )
    .await?;
    Ok(rows.into_iter().next())
}

/// Active/inactive counts for the chips, honouring class and search filters.
pub async fn account_counts(
    exec: impl PgExecutor<'_>,
    role: Role,
    class_id: Option<Uuid>,
    q: Option<&str>,
) -> Result<AccountCounts, sqlx::Error> {
    let pattern = q.map(super::classes::like_pattern);
    let row = sqlx::query!(
        r#"SELECT count(*) FILTER (WHERE status = 'active') AS "active!",
                  count(*) FILTER (WHERE status = 'inactive') AS "inactive!"
           FROM users u
           WHERE u.role = ($1::text)::user_role
             AND ($2::uuid IS NULL OR u.class_id = $2)
             AND ($3::text IS NULL OR u.full_name ILIKE $3 ESCAPE '\'
                  OR u.username::text ILIKE $3 ESCAPE '\' OR u.nisn ILIKE $3 ESCAPE '\')"#,
        role.as_str(),
        class_id,
        pattern.as_deref(),
    )
    .fetch_one(exec)
    .await?;
    Ok(AccountCounts {
        active: row.active,
        inactive: row.inactive,
    })
}

pub async fn find_by_id(
    exec: impl PgExecutor<'_>,
    id: Uuid,
) -> Result<Option<UserRecord>, sqlx::Error> {
    let row = sqlx::query_as!(
        Row,
        r#"SELECT id, role::text AS "role!", username::text AS "username!", password_hash,
                  full_name, nisn, class_id, status::text AS "status!",
                  failed_login_count, locked_until, last_login_at
           FROM users WHERE id = $1"#,
        id
    )
    .fetch_optional(exec)
    .await?;
    row.map(UserRecord::try_from).transpose()
}

/// Profile fields editable by the super admin (password via `reset_credentials`).
pub async fn update_account(
    exec: impl PgExecutor<'_>,
    id: Uuid,
    full_name: &str,
    username: &str,
    nisn: Option<&str>,
    class_id: Option<Uuid>,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        r#"UPDATE users
           SET full_name = $2, username = ($3::text)::citext, nisn = $4, class_id = $5
           WHERE id = $1"#,
        id,
        full_name,
        username,
        nisn,
        class_id,
    )
    .execute(exec)
    .await?;
    Ok(())
}

pub async fn set_status(
    exec: impl PgExecutor<'_>,
    id: Uuid,
    status: AccountStatus,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE users SET status = ($2::text)::account_status WHERE id = $1",
        id,
        status.as_str(),
    )
    .execute(exec)
    .await?;
    Ok(())
}

/// Active teachers for the teaching-assignment selects.
#[derive(Debug, Clone)]
pub struct TeacherRef {
    pub id: Uuid,
    pub full_name: String,
    pub username: String,
}

pub async fn list_active_teachers(
    exec: impl PgExecutor<'_>,
) -> Result<Vec<TeacherRef>, sqlx::Error> {
    sqlx::query_as!(
        TeacherRef,
        r#"SELECT id, full_name, username::text AS "username!" FROM users
           WHERE role = 'teacher' AND status = 'active' ORDER BY full_name"#
    )
    .fetch_all(exec)
    .await
}

/// Ids among `ids` that are active teachers (validation for assignments).
pub async fn active_teacher_ids(
    exec: impl PgExecutor<'_>,
    ids: &[Uuid],
) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar!(
        "SELECT id FROM users WHERE role = 'teacher' AND status = 'active' AND id = ANY($1)",
        ids
    )
    .fetch_all(exec)
    .await
}
