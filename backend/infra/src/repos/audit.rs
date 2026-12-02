//! `audit_logs` (PRD 9, `docs/TRD.md` 4). Actions are dotted strings such as
//! `setup.completed`, `auth.login`, `auth.logout`, `superadmin.password_reset`.

use sqlx::PgExecutor;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct AuditEntry<'a> {
    pub actor_id: Option<Uuid>,
    pub action: &'a str,
    pub entity: &'a str,
    pub entity_id: Option<String>,
    pub payload: serde_json::Value,
}

pub async fn insert(exec: impl PgExecutor<'_>, entry: &AuditEntry<'_>) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO audit_logs (id, actor_id, action, entity, entity_id, payload) VALUES ($1, $2, $3, $4, $5, $6)",
        Uuid::now_v7(),
        entry.actor_id,
        entry.action,
        entry.entity,
        entry.entity_id.as_deref(),
        entry.payload,
    )
    .execute(exec)
    .await?;
    Ok(())
}

/// Monthly partition of `audit_logs` (`docs/TRD.md` 8): name and bounds
/// `[from, to)` in UTC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonthPartition {
    pub name: String,
    pub from: time::Date,
    pub to: time::Date,
}

/// The partitions for the `ahead` months after the month of `now`. The
/// current month is left to `audit_logs_default`: rows for it may already sit
/// there, and attaching a partition over them would fail.
pub fn upcoming_partitions(now: time::OffsetDateTime, ahead: u8) -> Vec<MonthPartition> {
    let today = now.to_offset(time::UtcOffset::UTC).date();
    let mut year = today.year();
    let mut month = today.month();
    let mut out = Vec::with_capacity(usize::from(ahead));
    for _ in 0..ahead {
        if month == time::Month::December {
            year += 1;
        }
        month = month.next();
        let from = first_of(year, month);
        let (to_year, to_month) = if month == time::Month::December {
            (year + 1, time::Month::January)
        } else {
            (year, month.next())
        };
        let to = first_of(to_year, to_month);
        if let (Some(from), Some(to)) = (from, to) {
            out.push(MonthPartition {
                name: format!("audit_logs_y{:04}m{:02}", year, u8::from(month)),
                from,
                to,
            });
        }
    }
    out
}

fn first_of(year: i32, month: time::Month) -> Option<time::Date> {
    time::Date::from_calendar_date(year, month, 1).ok()
}

/// Creates the partition if it does not exist yet; returns `true` when it was
/// created. The name and bounds come from [`upcoming_partitions`] (digits
/// only), never from user input, so formatting them into DDL is safe.
pub async fn ensure_partition(
    pool: &sqlx::PgPool,
    partition: &MonthPartition,
) -> Result<bool, sqlx::Error> {
    let exists: bool = sqlx::query_scalar("SELECT to_regclass($1) IS NOT NULL")
        .bind(&partition.name)
        .fetch_one(pool)
        .await?;
    if exists {
        return Ok(false);
    }
    let ddl = format!(
        "CREATE TABLE IF NOT EXISTS {} PARTITION OF audit_logs \
         FOR VALUES FROM ('{} 00:00:00+00') TO ('{} 00:00:00+00')",
        partition.name, partition.from, partition.to
    );
    sqlx::query(&ddl).execute(pool).await?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::datetime;

    #[test]
    fn upcoming_partitions_skip_current_month_and_roll_over_the_year() {
        let parts = upcoming_partitions(datetime!(2026-11-17 10:00 UTC), 2);
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[0].name, "audit_logs_y2026m12");
        assert_eq!(parts[0].from.to_string(), "2026-12-01");
        assert_eq!(parts[0].to.to_string(), "2027-01-01");
        assert_eq!(parts[1].name, "audit_logs_y2027m01");
        assert_eq!(parts[1].to.to_string(), "2027-02-01");
    }

    #[test]
    fn local_time_near_midnight_uses_the_utc_month() {
        // 1 Desember 05.00 WIB is still 30 November in UTC.
        let parts = upcoming_partitions(datetime!(2026-12-01 05:00 +7), 1);
        assert_eq!(parts[0].name, "audit_logs_y2026m12");
    }
}
