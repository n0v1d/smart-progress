//! Queries on days off and moved sessions. Every one is scoped by user.

use chrono::NaiveDate;
use momentum_domain::{breaks::Held, shop::Item};
use sqlx::PgConnection;
use uuid::Uuid;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ExceptionRow {
    pub journey_id: Option<Uuid>,
    pub local_date: NaiveDate,
    pub kind: String,
    pub moved_from: Option<NaiveDate>,
}

pub async fn exceptions(
    db: &mut PgConnection,
    user_id: Uuid,
) -> Result<Vec<ExceptionRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT journey_id, local_date, kind, moved_from FROM day_exceptions
         WHERE user_id = $1 ORDER BY local_date, journey_id NULLS FIRST",
    )
    .bind(user_id)
    .fetch_all(db)
    .await
}

#[allow(clippy::too_many_arguments)] // one row's columns
pub async fn set(
    db: &mut PgConnection,
    user_id: Uuid,
    journey_id: Option<Uuid>,
    date: NaiveDate,
    kind: &str,
    moved_from: Option<NaiveDate>,
    break_id: Option<Uuid>,
    seq: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO day_exceptions
             (user_id, journey_id, local_date, kind, moved_from, change_seq, break_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         ON CONFLICT (user_id, local_date, journey_id)
         DO UPDATE SET kind = excluded.kind, moved_from = excluded.moved_from,
             change_seq = excluded.change_seq, break_id = excluded.break_id",
    )
    .bind(user_id)
    .bind(journey_id)
    .bind(date)
    .bind(kind)
    .bind(moved_from)
    .bind(seq)
    .bind(break_id)
    .execute(db)
    .await?;
    Ok(())
}

/// Removes the days in a range for one journey, or the ones for every journey.
/// A session moved away from a removed day goes back. Days of a break that have
/// passed stay, and a break with no days left is given back.
pub async fn clear(
    db: &mut PgConnection,
    user_id: Uuid,
    journey_id: Option<Uuid>,
    from: NaiveDate,
    to: NaiveDate,
    today: NaiveDate,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "DELETE FROM day_exceptions
         WHERE user_id = $1 AND journey_id IS NOT DISTINCT FROM $2
           AND (local_date BETWEEN $3 AND $4 OR moved_from BETWEEN $3 AND $4)
           AND (break_id IS NULL OR local_date >= $5)",
    )
    .bind(user_id)
    .bind(journey_id)
    .bind(from)
    .bind(to)
    .bind(today)
    .execute(&mut *db)
    .await?;
    sqlx::query(
        "DELETE FROM breaks b WHERE b.user_id = $1
           AND NOT EXISTS (SELECT 1 FROM day_exceptions e WHERE e.break_id = b.id)",
    )
    .bind(user_id)
    .execute(db)
    .await?;
    Ok(())
}

/// Bought days-off items not yet used.
pub async fn held(db: &mut PgConnection, user_id: Uuid) -> Result<Held, sqlx::Error> {
    let (longer, extra): (i64, i64) = sqlx::query_as(
        "SELECT
             (SELECT count(*) FROM purchases WHERE user_id = $1 AND item = $2)
               - (SELECT COALESCE(SUM(longer_used), 0) FROM breaks WHERE user_id = $1),
             (SELECT count(*) FROM purchases WHERE user_id = $1 AND item = $3)
               - (SELECT count(*) FROM breaks WHERE user_id = $1 AND extra_used)",
    )
    .bind(user_id)
    .bind(Item::LongerBreak.code())
    .bind(Item::ExtraBreak.code())
    .fetch_one(db)
    .await?;
    Ok(Held {
        longer: u32::try_from(longer).unwrap_or(0),
        extra: u32::try_from(extra).unwrap_or(0),
    })
}

/// Breaks that start in the same month as `date`.
pub async fn booked_in_month(
    db: &mut PgConnection,
    user_id: Uuid,
    date: NaiveDate,
) -> Result<u32, sqlx::Error> {
    let count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM breaks
         WHERE user_id = $1 AND date_trunc('month', from_date) = date_trunc('month', $2::date)",
    )
    .bind(user_id)
    .bind(date)
    .fetch_one(db)
    .await?;
    Ok(u32::try_from(count).unwrap_or(0))
}
