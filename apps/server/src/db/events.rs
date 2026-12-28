//! Queries on the progress log.

use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use sqlx::PgConnection;
use uuid::Uuid;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct EventRow {
    pub id: Uuid,
    pub journey_id: Uuid,
    pub metric_id: Uuid,
    pub sequence: i64,
    pub kind: String,
    pub amount: Decimal,
    pub occurred_at: DateTime<Utc>,
    pub local_date: NaiveDate,
    pub note: String,
    pub voided_at: Option<DateTime<Utc>>,
    pub void_reason: Option<String>,
}

/// Every event, including voided ones, of all journeys or just one.
pub async fn list(
    db: &mut PgConnection,
    user_id: Uuid,
    journey: Option<Uuid>,
) -> Result<Vec<EventRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT id, journey_id, metric_id, sequence, kind, amount, occurred_at, local_date,
                note, voided_at, void_reason
         FROM progress_events
         WHERE user_id = $1 AND ($2::uuid IS NULL OR journey_id = $2)",
    )
    .bind(user_id)
    .bind(journey)
    .fetch_all(db)
    .await
}

pub async fn get(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
) -> Result<Option<EventRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT e.id, e.journey_id, e.metric_id, e.sequence, e.kind, e.amount, e.occurred_at,
                e.local_date, e.note, e.voided_at, e.void_reason
         FROM progress_events e
         JOIN journeys j ON j.user_id = e.user_id AND j.id = e.journey_id
         WHERE e.user_id = $1 AND e.id = $2 AND j.deleted_at IS NULL",
    )
    .bind(user_id)
    .bind(id)
    .fetch_optional(db)
    .await
}

pub async fn void(
    db: &mut PgConnection,
    user_id: Uuid,
    id: Uuid,
    reason: &str,
    seq: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE progress_events SET voided_at = now(), void_reason = $3, change_seq = $4
         WHERE user_id = $1 AND id = $2 AND voided_at IS NULL",
    )
    .bind(user_id)
    .bind(id)
    .bind(reason)
    .bind(seq)
    .execute(db)
    .await?;
    Ok(())
}
