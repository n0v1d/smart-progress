//! Tasks, subtasks, what they wait for, and weighted milestones.
//! The rules themselves are in `momentum_domain`.

use std::collections::HashMap;

use axum::http::StatusCode;
use chrono::{DateTime, NaiveDate, Utc};
use momentum_domain::{progress, tasks, tracking::Method};
use rust_decimal::{Decimal, RoundingStrategy};
use serde::Serialize;
use sqlx::{PgConnection, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    db::{
        projects as store,
        projects::{MilestoneRow, NeedRow, TaskRow},
        users,
    },
    error::ApiError,
    extract::Operation,
    services::{
        journeys::{self, Journey},
        write::{Begin, Saved, Write, when},
    },
};

const MOST_TASKS: usize = 200;
const MOST_MILESTONES: usize = 50;

#[derive(Debug, Serialize, ToSchema)]
pub struct Task {
    pub id: Uuid,
    /// Set on a subtask.
    pub parent_id: Option<Uuid>,
    pub title: String,
    /// `low`, `normal` or `high`.
    pub priority: String,
    pub weight: i16,
    pub due_date: Option<NaiveDate>,
    /// Ticked, or for a task with subtasks, all of them are.
    pub done: bool,
    /// The day it counted as work. Empty when done before being tracked.
    pub done_on: Option<NaiveDate>,
    pub has_subtasks: bool,
    /// The tasks it was set to wait for.
    pub needs: Vec<Uuid>,
    /// Unfinished tasks in its way, including its parent's.
    pub blocked_by: Vec<Uuid>,
    pub revision: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TaskList {
    pub items: Vec<Task>,
    /// The journey with its numbers worked out again.
    pub journey: Journey,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Milestone {
    pub id: Uuid,
    pub title: String,
    pub weight: i16,
    /// 0 to 100.
    pub percent: i16,
    pub due_date: Option<NaiveDate>,
    pub completed_on: Option<NaiveDate>,
    pub revision: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MilestoneList {
    pub items: Vec<Milestone>,
    /// The weighted percentage with two decimals. Empty without milestones.
    pub overall: Option<String>,
    pub journey: Journey,
}

/// One journey's tasks as the rules see them, keeping the rows' order.
pub fn tree(rows: &[&TaskRow], needs: &[NeedRow]) -> Vec<tasks::Task> {
    let index: HashMap<Uuid, usize> = rows.iter().enumerate().map(|(i, r)| (r.id, i)).collect();
    rows.iter()
        .map(|row| tasks::Task {
            parent: row.parent_id.and_then(|id| index.get(&id).copied()),
            needs: needs
                .iter()
                .filter(|n| n.task_id == row.id)
                .filter_map(|n| index.get(&n.needs_id).copied())
                .collect(),
            weight: u32::try_from(row.weight).unwrap_or(1),
            ticked: row.completed_at.is_some(),
            priority_rank: match row.priority.as_str() {
                "high" => 0,
                "normal" => 1,
                _ => 2,
            },
            due: row.due_date,
        })
        .collect()
}

/// The weighted percentage of some milestones, rounded down to two places.
pub fn overall(rows: &[&MilestoneRow]) -> Option<Decimal> {
    let parts: Vec<_> = rows
        .iter()
        .map(|m| progress::Weighted {
            weight: Decimal::from(m.weight),
            completion: Decimal::from(m.percent),
        })
        .collect();
    progress::weighted_percent(&parts)
        .map(|p| p.round_dp_with_strategy(2, RoundingStrategy::ToZero))
}

async fn task_list(
    db: &mut PgConnection,
    user_id: Uuid,
    journey_id: Uuid,
) -> Result<TaskList, ApiError> {
    let journey = journeys::one(db, user_id, journey_id).await?;
    let rows = store::tasks(db, user_id, Some(journey_id)).await?;
    let needs = store::needs(db, user_id, Some(journey_id)).await?;
    let tree = tree(&rows.iter().collect::<Vec<_>>(), &needs);
    let items = rows
        .iter()
        .enumerate()
        .map(|(i, row)| Task {
            id: row.id,
            parent_id: row.parent_id,
            title: row.title.clone(),
            priority: row.priority.clone(),
            weight: row.weight,
            due_date: row.due_date,
            done: tasks::is_done(&tree, i),
            done_on: row.completed_on,
            has_subtasks: !tasks::is_leaf(&tree, i),
            needs: tree[i].needs.iter().map(|&n| rows[n].id).collect(),
            blocked_by: tasks::blocked_by(&tree, i)
                .into_iter()
                .map(|n| rows[n].id)
                .collect(),
            revision: row.revision,
        })
        .collect();
    Ok(TaskList { items, journey })
}

pub async fn list_tasks(
    pool: &PgPool,
    user_id: Uuid,
    journey_id: Uuid,
) -> Result<TaskList, ApiError> {
    let mut db = pool.acquire().await?;
    task_list(&mut db, user_id, journey_id).await
}

/// What can be typed about a task.
pub struct TaskInput {
    pub title: String,
    pub priority: String,
    pub weight: i16,
    pub due_date: Option<NaiveDate>,
    pub needs: Vec<Uuid>,
}

/// Replaces what a task waits for, refusing anything that could never finish.
async fn set_needs(
    write: &mut Write<'_>,
    journey_id: Uuid,
    task_id: Uuid,
    needs: &[Uuid],
) -> Result<(), ApiError> {
    sqlx::query("DELETE FROM task_dependencies WHERE user_id = $1 AND task_id = $2")
        .bind(write.user_id)
        .bind(task_id)
        .execute(&mut *write.tx)
        .await?;
    let rows = store::tasks(&mut write.tx, write.user_id, Some(journey_id)).await?;
    for &needed in needs {
        if needed == task_id || !rows.iter().any(|r| r.id == needed) {
            return Err(ApiError::field(
                "needs",
                "Choose other tasks of this journey.",
            ));
        }
        sqlx::query(
            "INSERT INTO task_dependencies (user_id, journey_id, task_id, needs_id)
             VALUES ($1, $2, $3, $4) ON CONFLICT DO NOTHING",
        )
        .bind(write.user_id)
        .bind(journey_id)
        .bind(task_id)
        .bind(needed)
        .execute(&mut *write.tx)
        .await?;
    }
    let edges = store::needs(&mut write.tx, write.user_id, Some(journey_id)).await?;
    if tasks::deadlocked(&tree(&rows.iter().collect::<Vec<_>>(), &edges)) {
        return Err(ApiError::field(
            "needs",
            "Those tasks would end up waiting for each other.",
        ));
    }
    Ok(())
}

async fn local_today(write: &mut Write<'_>) -> Result<NaiveDate, ApiError> {
    journeys::today(&mut write.tx, write.user_id).await
}

pub async fn add_task(
    pool: &PgPool,
    user_id: Uuid,
    op: &Operation,
    journey_id: Uuid,
    parent_id: Option<Uuid>,
    done_before: bool,
    input: TaskInput,
) -> Result<Saved, ApiError> {
    let mut write = match Write::begin(pool, user_id, op).await? {
        Begin::Repeat(saved) => return Ok(saved),
        Begin::New(write) => write,
    };
    journeys::one(&mut write.tx, user_id, journey_id).await?;
    let rows = store::tasks(&mut write.tx, user_id, Some(journey_id)).await?;
    if rows.len() >= MOST_TASKS {
        return Err(ApiError::field(
            "title",
            "A journey holds 200 tasks at most.",
        ));
    }
    if let Some(parent) = parent_id {
        let parent = rows
            .iter()
            .find(|r| r.id == parent)
            .ok_or_else(|| ApiError::field("parent_id", "That task was not found."))?;
        if parent.parent_id.is_some() {
            return Err(ApiError::field(
                "parent_id",
                "A subtask cannot have its own.",
            ));
        }
        if parent.completed_at.is_some() {
            return Err(ApiError::field(
                "parent_id",
                "Reopen that task before splitting it.",
            ));
        }
    }
    let today = local_today(&mut write).await?;
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO tasks (user_id, journey_id, parent_id, title, priority, weight, due_date,
             added_on, completed_at, change_seq, created_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, CASE WHEN $9 THEN now() END, $10,
             clock_timestamp())
         RETURNING id",
    )
    .bind(user_id)
    .bind(journey_id)
    .bind(parent_id)
    .bind(&input.title)
    .bind(&input.priority)
    .bind(input.weight)
    .bind(input.due_date)
    .bind(today)
    .bind(done_before)
    .bind(write.seq)
    .fetch_one(&mut *write.tx)
    .await?;
    set_needs(&mut write, journey_id, id, &input.needs).await?;
    journeys::settle_completion(&mut write, journey_id).await?;
    let list = task_list(&mut write.tx, user_id, journey_id).await?;
    write.finish(StatusCode::CREATED, &list).await
}

/// The journey of a task that must exist.
async fn task_journey(write: &mut Write<'_>, task_id: Uuid) -> Result<Uuid, ApiError> {
    store::journey_of_task(&mut write.tx, write.user_id, task_id)
        .await?
        .ok_or(ApiError::NotFound)
}

pub async fn update_task(
    pool: &PgPool,
    user_id: Uuid,
    op: &Operation,
    task_id: Uuid,
    base_revision: i64,
    input: TaskInput,
) -> Result<Saved, ApiError> {
    let mut write = match Write::begin(pool, user_id, op).await? {
        Begin::Repeat(saved) => return Ok(saved),
        Begin::New(write) => write,
    };
    let journey_id = task_journey(&mut write, task_id).await?;
    let changed = sqlx::query(
        "UPDATE tasks SET title = $3, priority = $4, weight = $5, due_date = $6,
             revision = revision + 1, change_seq = $7, updated_at = now()
         WHERE user_id = $1 AND id = $2 AND revision = $8",
    )
    .bind(user_id)
    .bind(task_id)
    .bind(&input.title)
    .bind(&input.priority)
    .bind(input.weight)
    .bind(input.due_date)
    .bind(write.seq)
    .bind(base_revision)
    .execute(&mut *write.tx)
    .await?;
    if changed.rows_affected() == 0 {
        return Err(ApiError::StaleRevision);
    }
    set_needs(&mut write, journey_id, task_id, &input.needs).await?;
    journeys::settle_completion(&mut write, journey_id).await?;
    let list = task_list(&mut write.tx, user_id, journey_id).await?;
    write.finish(StatusCode::OK, &list).await
}

/// Ticks or unticks a task without subtasks.
pub async fn complete_task(
    pool: &PgPool,
    user_id: Uuid,
    op: &Operation,
    task_id: Uuid,
    done: bool,
    at: Option<DateTime<Utc>>,
) -> Result<Saved, ApiError> {
    let mut write = match Write::begin(pool, user_id, op).await? {
        Begin::Repeat(saved) => return Ok(saved),
        Begin::New(write) => write,
    };
    let journey_id = task_journey(&mut write, task_id).await?;
    let rows = store::tasks(&mut write.tx, user_id, Some(journey_id)).await?;
    let needs = store::needs(&mut write.tx, user_id, Some(journey_id)).await?;
    let tree = tree(&rows.iter().collect::<Vec<_>>(), &needs);
    let index = rows
        .iter()
        .position(|r| r.id == task_id)
        .ok_or(ApiError::NotFound)?;
    if !tasks::is_leaf(&tree, index) {
        return Err(ApiError::field("done", "Tick its subtasks instead."));
    }
    // Ticking what is already ticked keeps the day it was first done.
    if done != rows[index].completed_at.is_some() {
        if done && !tasks::blocked_by(&tree, index).is_empty() {
            return Err(ApiError::Blocked);
        }
        if !done && let Some(on) = rows[index].completed_on {
            let today = local_today(&mut write).await?;
            crate::services::progress::check_recent(on, today)?;
        }
        let at = when("at", at)?;
        let user = users::get(&mut *write.tx, user_id).await?;
        let today = at
            .with_timezone(&journeys::timezone(&user.timezone)?)
            .date_naive();
        sqlx::query(
            "UPDATE tasks SET completed_at = $3, completed_on = $4, revision = revision + 1,
                 change_seq = $5, updated_at = now()
             WHERE user_id = $1 AND id = $2",
        )
        .bind(user_id)
        .bind(task_id)
        .bind(done.then_some(at))
        .bind(done.then_some(today))
        .bind(write.seq)
        .execute(&mut *write.tx)
        .await?;
    }
    journeys::settle_completion(&mut write, journey_id).await?;
    let list = task_list(&mut write.tx, user_id, journey_id).await?;
    write.finish(StatusCode::OK, &list).await
}

/// Removes a task and its subtasks. Nothing waits for them any more.
pub async fn delete_task(
    pool: &PgPool,
    user_id: Uuid,
    op: &Operation,
    task_id: Uuid,
) -> Result<Saved, ApiError> {
    let mut write = match Write::begin(pool, user_id, op).await? {
        Begin::Repeat(saved) => return Ok(saved),
        Begin::New(write) => write,
    };
    let journey_id = task_journey(&mut write, task_id).await?;
    sqlx::query(
        "UPDATE tasks SET deleted_at = now(), revision = revision + 1, change_seq = $3
         WHERE user_id = $1 AND (id = $2 OR parent_id = $2) AND deleted_at IS NULL",
    )
    .bind(user_id)
    .bind(task_id)
    .bind(write.seq)
    .execute(&mut *write.tx)
    .await?;
    journeys::settle_completion(&mut write, journey_id).await?;
    let list = task_list(&mut write.tx, user_id, journey_id).await?;
    write.finish(StatusCode::OK, &list).await
}

async fn milestone_list(
    db: &mut PgConnection,
    user_id: Uuid,
    journey_id: Uuid,
) -> Result<MilestoneList, ApiError> {
    let journey = journeys::one(db, user_id, journey_id).await?;
    let user = users::get(&mut *db, user_id).await?;
    let zone = journeys::timezone(&user.timezone)?;
    let rows = store::milestones(db, user_id, Some(journey_id)).await?;
    let overall = overall(&rows.iter().collect::<Vec<_>>()).map(journeys::amount);
    let items = rows
        .into_iter()
        .map(|row| Milestone {
            id: row.id,
            title: row.title,
            weight: row.weight,
            percent: row.percent,
            due_date: row.due_date,
            completed_on: row
                .completed_at
                .map(|at| at.with_timezone(&zone).date_naive()),
            revision: row.revision,
        })
        .collect();
    Ok(MilestoneList {
        items,
        overall,
        journey,
    })
}

pub async fn list_milestones(
    pool: &PgPool,
    user_id: Uuid,
    journey_id: Uuid,
) -> Result<MilestoneList, ApiError> {
    let mut db = pool.acquire().await?;
    milestone_list(&mut db, user_id, journey_id).await
}

pub struct MilestoneInput {
    pub title: String,
    pub weight: i16,
    pub percent: i16,
    pub due_date: Option<NaiveDate>,
}

/// A journey measured by milestones shows their percentage, so changing them is
/// a change to the measure too.
async fn touch_measure(write: &mut Write<'_>, journey_id: Uuid) -> Result<(), ApiError> {
    sqlx::query(
        "UPDATE metrics SET revision = revision + 1, change_seq = $3, updated_at = now()
         WHERE user_id = $1 AND journey_id = $2 AND is_primary AND deleted_at IS NULL
           AND method = $4",
    )
    .bind(write.user_id)
    .bind(journey_id)
    .bind(write.seq)
    .bind(Method::Milestones.name())
    .execute(&mut *write.tx)
    .await?;
    Ok(())
}

pub async fn add_milestone(
    pool: &PgPool,
    user_id: Uuid,
    op: &Operation,
    journey_id: Uuid,
    input: MilestoneInput,
) -> Result<Saved, ApiError> {
    let mut write = match Write::begin(pool, user_id, op).await? {
        Begin::Repeat(saved) => return Ok(saved),
        Begin::New(write) => write,
    };
    journeys::one(&mut write.tx, user_id, journey_id).await?;
    let rows = store::milestones(&mut write.tx, user_id, Some(journey_id)).await?;
    if rows.len() >= MOST_MILESTONES {
        return Err(ApiError::field(
            "title",
            "A journey holds 50 milestones at most.",
        ));
    }
    sqlx::query(
        "INSERT INTO milestones (user_id, journey_id, title, weight, percent, due_date,
             completed_at, change_seq, created_at)
         VALUES ($1, $2, $3, $4, $5, $6, CASE WHEN $5 = 100 THEN now() END, $7,
             clock_timestamp())",
    )
    .bind(user_id)
    .bind(journey_id)
    .bind(&input.title)
    .bind(input.weight)
    .bind(input.percent)
    .bind(input.due_date)
    .bind(write.seq)
    .execute(&mut *write.tx)
    .await?;
    touch_measure(&mut write, journey_id).await?;
    journeys::settle_completion(&mut write, journey_id).await?;
    let list = milestone_list(&mut write.tx, user_id, journey_id).await?;
    write.finish(StatusCode::CREATED, &list).await
}

async fn milestone_journey(write: &mut Write<'_>, id: Uuid) -> Result<Uuid, ApiError> {
    store::journey_of_milestone(&mut write.tx, write.user_id, id)
        .await?
        .ok_or(ApiError::NotFound)
}

pub async fn update_milestone(
    pool: &PgPool,
    user_id: Uuid,
    op: &Operation,
    milestone_id: Uuid,
    base_revision: i64,
    input: MilestoneInput,
) -> Result<Saved, ApiError> {
    let mut write = match Write::begin(pool, user_id, op).await? {
        Begin::Repeat(saved) => return Ok(saved),
        Begin::New(write) => write,
    };
    let journey_id = milestone_journey(&mut write, milestone_id).await?;
    let changed = sqlx::query(
        "UPDATE milestones SET title = $3, weight = $4, percent = $5, due_date = $6,
             completed_at = CASE WHEN $5 = 100 THEN COALESCE(completed_at, now()) END,
             revision = revision + 1, change_seq = $7, updated_at = now()
         WHERE user_id = $1 AND id = $2 AND revision = $8",
    )
    .bind(user_id)
    .bind(milestone_id)
    .bind(&input.title)
    .bind(input.weight)
    .bind(input.percent)
    .bind(input.due_date)
    .bind(write.seq)
    .bind(base_revision)
    .execute(&mut *write.tx)
    .await?;
    if changed.rows_affected() == 0 {
        return Err(ApiError::StaleRevision);
    }
    touch_measure(&mut write, journey_id).await?;
    journeys::settle_completion(&mut write, journey_id).await?;
    let list = milestone_list(&mut write.tx, user_id, journey_id).await?;
    write.finish(StatusCode::OK, &list).await
}

pub async fn delete_milestone(
    pool: &PgPool,
    user_id: Uuid,
    op: &Operation,
    milestone_id: Uuid,
) -> Result<Saved, ApiError> {
    let mut write = match Write::begin(pool, user_id, op).await? {
        Begin::Repeat(saved) => return Ok(saved),
        Begin::New(write) => write,
    };
    let journey_id = milestone_journey(&mut write, milestone_id).await?;
    sqlx::query(
        "UPDATE milestones SET deleted_at = now(), revision = revision + 1, change_seq = $3
         WHERE user_id = $1 AND id = $2",
    )
    .bind(user_id)
    .bind(milestone_id)
    .bind(write.seq)
    .execute(&mut *write.tx)
    .await?;
    touch_measure(&mut write, journey_id).await?;
    journeys::settle_completion(&mut write, journey_id).await?;
    let list = milestone_list(&mut write.tx, user_id, journey_id).await?;
    write.finish(StatusCode::OK, &list).await
}
