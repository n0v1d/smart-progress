//! Task and milestone endpoints. Shapes are checked here; rules live in the service.

use axum::{
    Json,
    extract::{Path, State},
};
use chrono::NaiveDate;
use serde::Deserialize;
use utoipa::ToSchema;
use uuid::Uuid;

use super::validate;
use crate::{
    AppState,
    error::{ApiError, Problem},
    extract::{Auth, Keyed, Operation},
    services::{
        projects::{self, MilestoneInput, MilestoneList, TaskInput, TaskList},
        write::Saved,
    },
};

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct TaskFields {
    pub title: String,
    /// `low`, `normal` or `high`.
    pub priority: String,
    /// 1 to 100.
    pub weight: i16,
    pub due_date: Option<NaiveDate>,
    /// Tasks to finish before this one.
    #[serde(default)]
    pub needs: Vec<Uuid>,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct NewTask {
    /// Makes this a subtask.
    pub parent_id: Option<Uuid>,
    /// Finished before it was tracked: it counts, but not as work done today.
    #[serde(default)]
    pub done_before: bool,
    pub task: TaskFields,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateTask {
    pub base_revision: i64,
    pub task: TaskFields,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct TaskCompletion {
    pub done: bool,
    /// When it was done, if that was while offline.
    pub at: Option<chrono::DateTime<chrono::Utc>>,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct MilestoneFields {
    pub title: String,
    /// 1 to 1000.
    pub weight: i16,
    /// 0 to 100.
    pub percent: i16,
    pub due_date: Option<NaiveDate>,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateMilestone {
    pub base_revision: i64,
    pub milestone: MilestoneFields,
}

fn within(field: &'static str, value: i16, low: i16, high: i16) -> Result<i16, ApiError> {
    if (low..=high).contains(&value) {
        Ok(value)
    } else {
        Err(ApiError::field(field, "That number is out of range."))
    }
}

fn task(input: TaskFields) -> Result<TaskInput, ApiError> {
    if input.needs.len() > 20 {
        return Err(ApiError::field("needs", "Keep it to 20 tasks."));
    }
    Ok(TaskInput {
        title: validate::text("title", &input.title, 1, 200, "Name the task.")?,
        priority: validate::choice("priority", input.priority, &["low", "normal", "high"])?,
        weight: within("weight", input.weight, 1, 100)?,
        due_date: input.due_date,
        needs: input.needs,
    })
}

fn milestone(input: MilestoneFields) -> Result<MilestoneInput, ApiError> {
    Ok(MilestoneInput {
        title: validate::text("title", &input.title, 1, 200, "Name the milestone.")?,
        weight: within("weight", input.weight, 1, 1000)?,
        percent: within("percent", input.percent, 0, 100)?,
        due_date: input.due_date,
    })
}

#[utoipa::path(get, operation_id = "list_tasks", path = "/api/v1/journeys/{id}/tasks", tag = "tasks",
    params(("id" = Uuid, Path)),
    responses((status = 200, body = TaskList),
              (status = 404, body = Problem, content_type = "application/problem+json")))]
pub async fn tasks(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<TaskList>, ApiError> {
    Ok(Json(
        projects::list_tasks(&state.pool, auth.user_id, id).await?,
    ))
}

#[utoipa::path(post, operation_id = "add_task", path = "/api/v1/journeys/{id}/tasks", tag = "tasks",
    request_body = NewTask,
    params(("id" = Uuid, Path), ("Idempotency-Key" = Uuid, Header)),
    responses((status = 201, body = TaskList),
              (status = 422, body = Problem, content_type = "application/problem+json")))]
pub async fn add_task(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    Keyed { op, body }: Keyed<NewTask>,
) -> Result<Saved, ApiError> {
    projects::add_task(
        &state.pool,
        auth.user_id,
        &op,
        id,
        body.parent_id,
        body.done_before,
        task(body.task)?,
    )
    .await
}

#[utoipa::path(put, operation_id = "update_task", path = "/api/v1/tasks/{id}", tag = "tasks",
    request_body = UpdateTask,
    params(("id" = Uuid, Path), ("Idempotency-Key" = Uuid, Header)),
    responses((status = 200, body = TaskList),
              (status = 409, body = Problem, content_type = "application/problem+json"),
              (status = 422, body = Problem, content_type = "application/problem+json")))]
pub async fn update_task(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    Keyed { op, body }: Keyed<UpdateTask>,
) -> Result<Saved, ApiError> {
    projects::update_task(
        &state.pool,
        auth.user_id,
        &op,
        id,
        body.base_revision,
        task(body.task)?,
    )
    .await
}

#[utoipa::path(post, path = "/api/v1/tasks/{id}/completion", tag = "tasks",
    request_body = TaskCompletion,
    params(("id" = Uuid, Path), ("Idempotency-Key" = Uuid, Header)),
    responses((status = 200, body = TaskList),
              (status = 409, body = Problem, content_type = "application/problem+json")))]
pub async fn complete_task(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    Keyed { op, body }: Keyed<TaskCompletion>,
) -> Result<Saved, ApiError> {
    projects::complete_task(&state.pool, auth.user_id, &op, id, body.done, body.at).await
}

#[utoipa::path(delete, operation_id = "delete_task", path = "/api/v1/tasks/{id}", tag = "tasks",
    params(("id" = Uuid, Path), ("Idempotency-Key" = Uuid, Header)),
    responses((status = 200, body = TaskList),
              (status = 404, body = Problem, content_type = "application/problem+json")))]
pub async fn delete_task(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    op: Operation,
) -> Result<Saved, ApiError> {
    projects::delete_task(&state.pool, auth.user_id, &op, id).await
}

#[utoipa::path(get, operation_id = "list_milestones", path = "/api/v1/journeys/{id}/milestones", tag = "milestones",
    params(("id" = Uuid, Path)),
    responses((status = 200, body = MilestoneList),
              (status = 404, body = Problem, content_type = "application/problem+json")))]
pub async fn milestones(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<MilestoneList>, ApiError> {
    Ok(Json(
        projects::list_milestones(&state.pool, auth.user_id, id).await?,
    ))
}

#[utoipa::path(post, operation_id = "add_milestone", path = "/api/v1/journeys/{id}/milestones", tag = "milestones",
    request_body = MilestoneFields,
    params(("id" = Uuid, Path), ("Idempotency-Key" = Uuid, Header)),
    responses((status = 201, body = MilestoneList),
              (status = 422, body = Problem, content_type = "application/problem+json")))]
pub async fn add_milestone(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    Keyed { op, body }: Keyed<MilestoneFields>,
) -> Result<Saved, ApiError> {
    projects::add_milestone(&state.pool, auth.user_id, &op, id, milestone(body)?).await
}

#[utoipa::path(put, operation_id = "update_milestone", path = "/api/v1/milestones/{id}", tag = "milestones",
    request_body = UpdateMilestone,
    params(("id" = Uuid, Path), ("Idempotency-Key" = Uuid, Header)),
    responses((status = 200, body = MilestoneList),
              (status = 409, body = Problem, content_type = "application/problem+json"),
              (status = 422, body = Problem, content_type = "application/problem+json")))]
pub async fn update_milestone(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    Keyed { op, body }: Keyed<UpdateMilestone>,
) -> Result<Saved, ApiError> {
    projects::update_milestone(
        &state.pool,
        auth.user_id,
        &op,
        id,
        body.base_revision,
        milestone(body.milestone)?,
    )
    .await
}

#[utoipa::path(delete, operation_id = "delete_milestone", path = "/api/v1/milestones/{id}", tag = "milestones",
    params(("id" = Uuid, Path), ("Idempotency-Key" = Uuid, Header)),
    responses((status = 200, body = MilestoneList),
              (status = 404, body = Problem, content_type = "application/problem+json")))]
pub async fn delete_milestone(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    op: Operation,
) -> Result<Saved, ApiError> {
    projects::delete_milestone(&state.pool, auth.user_id, &op, id).await
}
