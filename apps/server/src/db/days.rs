//! Queries on days off and moved sessions. Every one is scoped by user.

use chrono::NaiveDate;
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

pub async fn set(
    db: &mut PgConnection,
    user_id: Uuid,
    journey_id: Option<Uuid>,
    date: NaiveDate,
    kind: &str,
    moved_from: Option<NaiveDate>,
    seq: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO day_exceptions (user_id, journey_id, local_date, kind, moved_from, change_seq)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (user_id, local_date, journey_id)
         DO UPDATE SET kind = excluded.kind, moved_from = excluded.moved_from,
             change_seq = excluded.change_seq",
    )
    .bind(user_id)
    .bind(journey_id)
    .bind(date)
    .bind(kind)
    .bind(moved_from)
    .bind(seq)
    .execute(db)
    .await?;
    Ok(())
}

/// Removes the days in a range for one journey, or the ones for every journey.
/// A session moved away from a removed day goes back.
pub async fn clear(
    db: &mut PgConnection,
    user_id: Uuid,
    journey_id: Option<Uuid>,
    from: NaiveDate,
    to: NaiveDate,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "DELETE FROM day_exceptions
         WHERE user_id = $1 AND journey_id IS NOT DISTINCT FROM $2
           AND (local_date BETWEEN $3 AND $4 OR moved_from BETWEEN $3 AND $4)",
    )
    .bind(user_id)
    .bind(journey_id)
    .bind(from)
    .bind(to)
    .execute(db)
    .await?;
    Ok(())
}
