//! Queries on journeys and what belongs to them. Every one is scoped by user.

use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use sqlx::PgConnection;
use uuid::Uuid;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct JourneyRow {
    pub id: Uuid,
    pub name: String,
    pub description: String,
    pub motivation: String,
    pub next_action: String,
    pub icon: String,
    pub accent: String,
    pub priority: String,
    pub status: String,
    pub category: Option<String>,
    pub cover_file_id: Option<Uuid>,
    pub start_date: NaiveDate,
    pub deadline: Option<NaiveDate>,
    pub completed_at: Option<DateTime<Utc>>,
    pub revision: i64,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct MetricRow {
    pub id: Uuid,
    pub journey_id: Uuid,
    pub method: String,
    pub unit_label: String,
    pub start_value: Decimal,
    pub target_value: Option<Decimal>,
    pub is_primary: bool,
    pub revision: i64,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ScheduleRow {
    pub journey_id: Uuid,
    pub effective_from: NaiveDate,
    pub mode: String,
    pub weekdays: Option<i16>,
    pub times_per_week: Option<i16>,
    pub full_target: Option<Decimal>,
    pub min_target: Option<Decimal>,
    pub weekly_target: Option<Decimal>,
}

/// A stretch of days a journey was not running.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct SpanRow {
    pub journey_id: Uuid,
    pub reason: String,
    pub from_date: NaiveDate,
    pub to_date: Option<NaiveDate>,
    pub restarts: bool,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct LinkRow {
    pub journey_id: Uuid,
    pub title: String,
    pub url: String,
}

/// All of a user's journeys, or just one. Deleted ones are never returned.
pub async fn list(
    db: &mut PgConnection,
    user_id: Uuid,
    only: Option<Uuid>,
) -> Result<Vec<JourneyRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT j.id, j.name, j.description, j.motivation, j.next_action, j.icon, j.accent,
                j.priority, j.status, c.name AS category, j.cover_file_id, j.start_date,
                j.deadline, j.completed_at, j.revision
         FROM journeys j
         LEFT JOIN categories c ON c.user_id = j.user_id AND c.id = j.category_id
         WHERE j.user_id = $1 AND j.deleted_at IS NULL AND ($2::uuid IS NULL OR j.id = $2)
         ORDER BY array_position(ARRAY['high', 'normal', 'low'], j.priority), j.created_at",
    )
    .bind(user_id)
    .bind(only)
    .fetch_all(db)
    .await
}

pub async fn metrics(
    db: &mut PgConnection,
    user_id: Uuid,
    journey: Option<Uuid>,
) -> Result<Vec<MetricRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT id, journey_id, method, unit_label, start_value, target_value, is_primary, revision
         FROM metrics
         WHERE user_id = $1 AND deleted_at IS NULL AND ($2::uuid IS NULL OR journey_id = $2)
         ORDER BY created_at, id",
    )
    .bind(user_id)
    .bind(journey)
    .fetch_all(db)
    .await
}

/// One live metric of a live journey.
pub async fn metric(
    db: &mut PgConnection,
    user_id: Uuid,
    metric_id: Uuid,
) -> Result<Option<MetricRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT m.id, m.journey_id, m.method, m.unit_label, m.start_value, m.target_value,
                m.is_primary, m.revision
         FROM metrics m
         JOIN journeys j ON j.user_id = m.user_id AND j.id = m.journey_id
         WHERE m.user_id = $1 AND m.id = $2 AND m.deleted_at IS NULL AND j.deleted_at IS NULL",
    )
    .bind(user_id)
    .bind(metric_id)
    .fetch_optional(db)
    .await
}

/// Every version of each journey's plan, oldest first.
pub async fn schedules(
    db: &mut PgConnection,
    user_id: Uuid,
    journey: Option<Uuid>,
) -> Result<Vec<ScheduleRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT journey_id, effective_from, mode, weekdays, times_per_week, full_target,
                min_target, weekly_target
         FROM schedule_versions
         WHERE user_id = $1 AND ($2::uuid IS NULL OR journey_id = $2)
         ORDER BY journey_id, effective_from",
    )
    .bind(user_id)
    .bind(journey)
    .fetch_all(db)
    .await
}

pub async fn spans(
    db: &mut PgConnection,
    user_id: Uuid,
    journey: Option<Uuid>,
) -> Result<Vec<SpanRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT journey_id, reason, from_date, to_date, restarts FROM journey_pauses
         WHERE user_id = $1 AND ($2::uuid IS NULL OR journey_id = $2)",
    )
    .bind(user_id)
    .bind(journey)
    .fetch_all(db)
    .await
}

pub async fn links(
    db: &mut PgConnection,
    user_id: Uuid,
    journey: Option<Uuid>,
) -> Result<Vec<LinkRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT journey_id, title, url FROM journey_links
         WHERE user_id = $1 AND ($2::uuid IS NULL OR journey_id = $2)
         ORDER BY journey_id, position",
    )
    .bind(user_id)
    .bind(journey)
    .fetch_all(db)
    .await
}

pub async fn category_names(
    db: &mut PgConnection,
    user_id: Uuid,
) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT c.name FROM categories c
         WHERE c.user_id = $1 AND EXISTS (
             SELECT 1 FROM journeys j
             WHERE j.user_id = c.user_id AND j.category_id = c.id AND j.deleted_at IS NULL)
         ORDER BY lower(c.name)",
    )
    .bind(user_id)
    .fetch_all(db)
    .await
}

/// The category with this name, ignoring letter case, creating it if needed.
pub async fn category(
    db: &mut PgConnection,
    user_id: Uuid,
    name: &str,
    seq: i64,
) -> Result<Uuid, sqlx::Error> {
    sqlx::query_scalar(
        "INSERT INTO categories (user_id, name, change_seq) VALUES ($1, $2, $3)
         ON CONFLICT (user_id, (lower(name))) DO UPDATE SET name = categories.name
         RETURNING id",
    )
    .bind(user_id)
    .bind(name)
    .bind(seq)
    .fetch_one(db)
    .await
}
