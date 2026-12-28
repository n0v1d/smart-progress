//! Queries on tasks and milestones. Every one is scoped by user.

use chrono::{DateTime, NaiveDate, Utc};
use sqlx::PgConnection;
use uuid::Uuid;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct TaskRow {
    pub id: Uuid,
    pub journey_id: Uuid,
    pub parent_id: Option<Uuid>,
    pub title: String,
    pub priority: String,
    pub weight: i16,
    pub due_date: Option<NaiveDate>,
    pub added_on: NaiveDate,
    pub completed_at: Option<DateTime<Utc>>,
    pub completed_on: Option<NaiveDate>,
    pub revision: i64,
}

#[derive(Debug, Clone, Copy, sqlx::FromRow)]
pub struct NeedRow {
    pub task_id: Uuid,
    pub needs_id: Uuid,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct MilestoneRow {
    pub id: Uuid,
    pub journey_id: Uuid,
    pub title: String,
    pub weight: i16,
    pub percent: i16,
    pub due_date: Option<NaiveDate>,
    pub completed_at: Option<DateTime<Utc>>,
    pub revision: i64,
}

/// A user's tasks, or one journey's, in the order they were added.
pub async fn tasks(
    db: &mut PgConnection,
    user_id: Uuid,
    journey: Option<Uuid>,
) -> Result<Vec<TaskRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT id, journey_id, parent_id, title, priority, weight, due_date, added_on,
                completed_at, completed_on, revision
         FROM tasks
         WHERE user_id = $1 AND deleted_at IS NULL AND ($2::uuid IS NULL OR journey_id = $2)
         ORDER BY created_at, id",
    )
    .bind(user_id)
    .bind(journey)
    .fetch_all(db)
    .await
}

/// What waits for what, among tasks that still exist.
pub async fn needs(
    db: &mut PgConnection,
    user_id: Uuid,
    journey: Option<Uuid>,
) -> Result<Vec<NeedRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT d.task_id, d.needs_id FROM task_dependencies d
         JOIN tasks a ON a.id = d.task_id AND a.deleted_at IS NULL
         JOIN tasks b ON b.id = d.needs_id AND b.deleted_at IS NULL
         WHERE d.user_id = $1 AND ($2::uuid IS NULL OR d.journey_id = $2)",
    )
    .bind(user_id)
    .bind(journey)
    .fetch_all(db)
    .await
}

pub async fn milestones(
    db: &mut PgConnection,
    user_id: Uuid,
    journey: Option<Uuid>,
) -> Result<Vec<MilestoneRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT id, journey_id, title, weight, percent, due_date, completed_at, revision
         FROM milestones
         WHERE user_id = $1 AND deleted_at IS NULL AND ($2::uuid IS NULL OR journey_id = $2)
         ORDER BY created_at, id",
    )
    .bind(user_id)
    .bind(journey)
    .fetch_all(db)
    .await
}

/// The journey a live task belongs to.
pub async fn journey_of_task(
    db: &mut PgConnection,
    user_id: Uuid,
    task_id: Uuid,
) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT t.journey_id FROM tasks t
         JOIN journeys j ON j.user_id = t.user_id AND j.id = t.journey_id
         WHERE t.user_id = $1 AND t.id = $2 AND t.deleted_at IS NULL AND j.deleted_at IS NULL",
    )
    .bind(user_id)
    .bind(task_id)
    .fetch_optional(db)
    .await
}

pub async fn journey_of_milestone(
    db: &mut PgConnection,
    user_id: Uuid,
    milestone_id: Uuid,
) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT m.journey_id FROM milestones m
         JOIN journeys j ON j.user_id = m.user_id AND j.id = m.journey_id
         WHERE m.user_id = $1 AND m.id = $2 AND m.deleted_at IS NULL AND j.deleted_at IS NULL",
    )
    .bind(user_id)
    .bind(milestone_id)
    .fetch_optional(db)
    .await
}
