//! Journey endpoints. Shapes are checked here; rules live in the service.

use axum::{
    Json,
    extract::{Path, State},
};
use chrono::NaiveDate;
use momentum_domain::{
    schedule::{Mode, Plan},
    status::Status,
    tracking::Method,
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use super::validate;
use crate::{
    AppState, db,
    error::{ApiError, Problem},
    extract::{Auth, Keyed, Operation},
    services::{
        journeys::{self, Details, Journey, JourneyLink, Measure},
        write::Saved,
    },
};

/// The daily plan. Leave it out for a journey without one.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ScheduleInput {
    /// `weekdays` or `times_per_week`.
    pub mode: String,
    pub weekdays: Option<i16>,
    pub times_per_week: Option<i16>,
    pub full_target: String,
    pub min_target: String,
    pub weekly_target: Option<String>,
}

/// Everything about a journey that can be edited. An update replaces all of it.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct JourneyInput {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub motivation: String,
    #[serde(default)]
    pub next_action: String,
    pub icon: String,
    pub accent: String,
    pub priority: String,
    pub category: Option<String>,
    pub cover_file_id: Option<Uuid>,
    /// Today, when left out of a new journey.
    pub start_date: Option<NaiveDate>,
    pub deadline: Option<NaiveDate>,
    /// Only when a journey measured by tasks is created: what there is to do.
    #[serde(default)]
    pub tasks: Vec<String>,
    #[serde(default)]
    pub links: Vec<JourneyLink>,
    pub unit_label: String,
    /// Progress already made before adding the journey.
    pub start_value: String,
    pub target_value: Option<String>,
    pub schedule: Option<ScheduleInput>,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct NewJourney {
    /// `count`, `pages`, `time`, `habit`, `percentage` or `custom`.
    pub method: String,
    /// `active`, `planned` or `idea`.
    pub status: String,
    pub details: JourneyInput,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateJourney {
    pub base_revision: i64,
    pub details: JourneyInput,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Transition {
    pub to: String,
    pub base_revision: i64,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct NewMetric {
    pub method: String,
    pub unit_label: String,
    pub start_value: String,
    pub target_value: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct Journeys {
    pub items: Vec<Journey>,
}

#[derive(Serialize, ToSchema)]
pub struct Categories {
    pub items: Vec<String>,
}

pub(super) fn method(name: &str) -> Result<Method, ApiError> {
    Method::from_name(name).ok_or_else(|| ApiError::field("method", "Unknown tracking method."))
}

pub(super) fn status(field: &'static str, name: &str) -> Result<Status, ApiError> {
    Status::from_name(name).ok_or_else(|| ApiError::field(field, "Unknown status."))
}

fn measure(
    unit_label: &str,
    start_value: &str,
    target_value: Option<&str>,
) -> Result<Measure, ApiError> {
    Ok(Measure {
        unit_label: validate::text("unit_label", unit_label, 1, 24, "Name the unit.")?,
        start_value: validate::decimal("start_value", start_value)?,
        target_value: target_value
            .map(|value| validate::decimal("target_value", value))
            .transpose()?,
    })
}

fn plan(input: ScheduleInput) -> Result<Plan, ApiError> {
    let small = |value: Option<i16>| value.and_then(|v| u8::try_from(v).ok()).unwrap_or(0);
    let mode = match input.mode.as_str() {
        "weekdays" => Mode::Weekdays(small(input.weekdays)),
        "times_per_week" => Mode::TimesPerWeek(small(input.times_per_week)),
        _ => return Err(ApiError::field("schedule.mode", "Unknown plan.")),
    };
    Ok(Plan {
        mode,
        full_target: validate::decimal("schedule.full_target", &input.full_target)?,
        min_target: validate::decimal("schedule.min_target", &input.min_target)?,
        weekly_target: input
            .weekly_target
            .map(|value| validate::decimal("schedule.weekly_target", &value))
            .transpose()?,
    })
}

pub(super) fn details(input: JourneyInput) -> Result<Details, ApiError> {
    let long = "That is too long.";
    if input.links.len() > 20 {
        return Err(ApiError::field("links", "Keep it to 20 links."));
    }
    let links = input
        .links
        .iter()
        .map(|link| validate::link(&link.title, &link.url))
        .collect::<Result<_, _>>()?;
    if input
        .start_date
        .zip(input.deadline)
        .is_some_and(|(s, d)| d < s)
    {
        return Err(ApiError::field(
            "deadline",
            "The deadline is before the start.",
        ));
    }
    Ok(Details {
        name: validate::text("name", &input.name, 1, 120, "Name your journey.")?,
        description: validate::text("description", &input.description, 0, 2000, long)?,
        motivation: validate::text("motivation", &input.motivation, 0, 1000, long)?,
        next_action: validate::text("next_action", &input.next_action, 0, 200, long)?,
        icon: validate::choice("icon", input.icon, &validate::ICONS)?,
        accent: validate::choice("accent", input.accent, &validate::ACCENTS)?,
        priority: validate::choice("priority", input.priority, &["low", "normal", "high"])?,
        category: input
            .category
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(|name| validate::text("category", name, 1, 40, long))
            .transpose()?,
        cover_file_id: input.cover_file_id,
        start_date: input.start_date,
        deadline: input.deadline,
        tasks: {
            if input.tasks.len() > 50 {
                return Err(ApiError::field("tasks", "Start with 50 tasks at most."));
            }
            input
                .tasks
                .iter()
                .map(|title| validate::text("tasks", title, 1, 200, "Name the task."))
                .collect::<Result<_, _>>()?
        },
        links,
        measure: measure(
            &input.unit_label,
            &input.start_value,
            input.target_value.as_deref(),
        )?,
        plan: input.schedule.map(plan).transpose()?,
    })
}

#[utoipa::path(get, operation_id = "list_journeys", path = "/api/v1/journeys", tag = "journeys",
    responses((status = 200, body = Journeys),
              (status = 401, body = Problem, content_type = "application/problem+json")))]
pub async fn list(State(state): State<AppState>, auth: Auth) -> Result<Json<Journeys>, ApiError> {
    let mut db = state.pool.acquire().await?;
    Ok(Json(Journeys {
        items: journeys::load(&mut db, auth.user_id, None).await?,
    }))
}

#[utoipa::path(get, operation_id = "show_journey", path = "/api/v1/journeys/{id}", tag = "journeys",
    params(("id" = Uuid, Path)),
    responses((status = 200, body = Journey),
              (status = 404, body = Problem, content_type = "application/problem+json")))]
pub async fn show(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<Journey>, ApiError> {
    Ok(Json(journeys::get(&state.pool, auth.user_id, id).await?))
}

#[utoipa::path(post, operation_id = "create_journey", path = "/api/v1/journeys", tag = "journeys", request_body = NewJourney,
    params(("Idempotency-Key" = Uuid, Header)),
    responses((status = 201, body = Journey),
              (status = 422, body = Problem, content_type = "application/problem+json")))]
pub async fn create(
    State(state): State<AppState>,
    auth: Auth,
    Keyed { op, body }: Keyed<NewJourney>,
) -> Result<Saved, ApiError> {
    let method = method(&body.method)?;
    let status = status("status", &body.status)?;
    journeys::create(
        &state.pool,
        auth.user_id,
        &op,
        method,
        status,
        details(body.details)?,
    )
    .await
}

#[utoipa::path(put, operation_id = "update_journey", path = "/api/v1/journeys/{id}", tag = "journeys", request_body = UpdateJourney,
    params(("id" = Uuid, Path), ("Idempotency-Key" = Uuid, Header)),
    responses((status = 200, body = Journey),
              (status = 404, body = Problem, content_type = "application/problem+json"),
              (status = 409, body = Problem, content_type = "application/problem+json")))]
pub async fn update(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    Keyed { op, body }: Keyed<UpdateJourney>,
) -> Result<Saved, ApiError> {
    journeys::update(
        &state.pool,
        auth.user_id,
        &op,
        id,
        body.base_revision,
        details(body.details)?,
    )
    .await
}

#[utoipa::path(delete, operation_id = "delete_journey", path = "/api/v1/journeys/{id}", tag = "journeys",
    params(("id" = Uuid, Path), ("Idempotency-Key" = Uuid, Header)),
    responses((status = 204),
              (status = 404, body = Problem, content_type = "application/problem+json")))]
pub async fn delete(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    op: Operation,
) -> Result<Saved, ApiError> {
    journeys::delete(&state.pool, auth.user_id, &op, id).await
}

#[utoipa::path(post, path = "/api/v1/journeys/{id}/transitions", tag = "journeys",
    request_body = Transition,
    params(("id" = Uuid, Path), ("Idempotency-Key" = Uuid, Header)),
    responses((status = 200, body = Journey),
              (status = 409, body = Problem, content_type = "application/problem+json")))]
pub async fn transition(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    Keyed { op, body }: Keyed<Transition>,
) -> Result<Saved, ApiError> {
    let next = status("to", &body.to)?;
    journeys::transition(&state.pool, auth.user_id, &op, id, body.base_revision, next).await
}

/// Names of the categories in use, for suggestions while typing.
#[utoipa::path(get, path = "/api/v1/categories", tag = "journeys",
    responses((status = 200, body = Categories)))]
pub async fn categories(
    State(state): State<AppState>,
    auth: Auth,
) -> Result<Json<Categories>, ApiError> {
    let mut db = state.pool.acquire().await?;
    Ok(Json(Categories {
        items: db::journeys::category_names(&mut db, auth.user_id).await?,
    }))
}

/// Tracks a second thing in a journey, such as hours spent on a course.
#[utoipa::path(post, path = "/api/v1/journeys/{id}/metrics", tag = "journeys",
    request_body = NewMetric,
    params(("id" = Uuid, Path), ("Idempotency-Key" = Uuid, Header)),
    responses((status = 201, body = Journey),
              (status = 422, body = Problem, content_type = "application/problem+json")))]
pub async fn add_metric(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    Keyed { op, body }: Keyed<NewMetric>,
) -> Result<Saved, ApiError> {
    let method = method(&body.method)?;
    let measure = measure(
        &body.unit_label,
        &body.start_value,
        body.target_value.as_deref(),
    )?;
    journeys::add_metric(&state.pool, auth.user_id, &op, id, method, measure).await
}

#[utoipa::path(delete, path = "/api/v1/metrics/{id}", tag = "journeys",
    params(("id" = Uuid, Path), ("Idempotency-Key" = Uuid, Header)),
    responses((status = 200, body = Journey),
              (status = 404, body = Problem, content_type = "application/problem+json")))]
pub async fn delete_metric(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    op: Operation,
) -> Result<Saved, ApiError> {
    journeys::delete_metric(&state.pool, auth.user_id, &op, id).await
}
