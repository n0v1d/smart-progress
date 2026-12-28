//! Reminder settings and the notification inbox.

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::Deserialize;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    AppState,
    error::{ApiError, Problem},
    extract::{Auth, Keyed, ValidJson},
    services::{
        reminders::{self, Delivery, Inbox, JourneyReminder, ReminderSettings, Reminders},
        write::Saved,
    },
};

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct JourneyReminderInput {
    /// `HH:MM`.
    pub at: String,
    /// One bit per day, Monday first.
    pub weekdays: i16,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Shown {
    pub ids: Vec<Uuid>,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Snooze {
    /// 1 to 10,080 (a week).
    pub minutes: i32,
}

#[utoipa::path(get, operation_id = "show_reminders", path = "/api/v1/reminders",
    tag = "reminders", responses((status = 200, body = Reminders)))]
pub async fn show(State(state): State<AppState>, auth: Auth) -> Result<Json<Reminders>, ApiError> {
    Ok(Json(reminders::show(&state.pool, auth.user_id).await?))
}

#[utoipa::path(put, operation_id = "save_reminders", path = "/api/v1/reminders",
    tag = "reminders", request_body = ReminderSettings,
    responses((status = 200, body = ReminderSettings),
              (status = 422, body = Problem, content_type = "application/problem+json")))]
pub async fn save(
    State(state): State<AppState>,
    auth: Auth,
    ValidJson(input): ValidJson<ReminderSettings>,
) -> Result<Json<ReminderSettings>, ApiError> {
    Ok(Json(
        reminders::save(&state.pool, auth.user_id, input).await?,
    ))
}

#[utoipa::path(put, operation_id = "set_journey_reminder", path = "/api/v1/journeys/{id}/reminder",
    tag = "reminders", request_body = JourneyReminderInput, params(("id" = Uuid, Path)),
    responses((status = 200, body = JourneyReminder),
              (status = 404, body = Problem, content_type = "application/problem+json")))]
pub async fn set_journey(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    ValidJson(input): ValidJson<JourneyReminderInput>,
) -> Result<Json<JourneyReminder>, ApiError> {
    if !(1..=127).contains(&input.weekdays) {
        return Err(ApiError::field("weekdays", "Choose at least one day."));
    }
    let at = reminders::parse_time("at", &input.at)?;
    Ok(Json(
        reminders::set_journey(&state.pool, auth.user_id, id, at, input.weekdays).await?,
    ))
}

#[utoipa::path(delete, operation_id = "remove_journey_reminder",
    path = "/api/v1/journeys/{id}/reminder", tag = "reminders", params(("id" = Uuid, Path)),
    responses((status = 204)))]
pub async fn remove_journey(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    reminders::remove_journey(&state.pool, auth.user_id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, operation_id = "list_notifications", path = "/api/v1/notifications",
    tag = "reminders", responses((status = 200, body = Inbox)))]
pub async fn inbox(State(state): State<AppState>, auth: Auth) -> Result<Json<Inbox>, ApiError> {
    Ok(Json(reminders::inbox(&state.pool, auth.user_id).await?))
}

#[utoipa::path(post, operation_id = "deliver_notifications",
    path = "/api/v1/notifications/deliver", tag = "reminders",
    responses((status = 200, body = Delivery)))]
pub async fn deliver(
    State(state): State<AppState>,
    auth: Auth,
) -> Result<Json<Delivery>, ApiError> {
    Ok(Json(
        reminders::deliver(&state.pool, auth.user_id, auth.device_id).await?,
    ))
}

#[utoipa::path(post, operation_id = "notifications_shown", path = "/api/v1/notifications/shown",
    tag = "reminders", request_body = Shown, responses((status = 204)))]
pub async fn shown(
    State(state): State<AppState>,
    auth: Auth,
    ValidJson(input): ValidJson<Shown>,
) -> Result<StatusCode, ApiError> {
    reminders::shown(&state.pool, auth.user_id, auth.device_id, &input.ids).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(post, operation_id = "read_notification", path = "/api/v1/notifications/{id}/read",
    tag = "reminders", params(("id" = Uuid, Path)),
    responses((status = 204),
              (status = 404, body = Problem, content_type = "application/problem+json")))]
pub async fn read(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    reminders::read(&state.pool, auth.user_id, Some(id)).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(post, operation_id = "read_all_notifications",
    path = "/api/v1/notifications/read-all", tag = "reminders", responses((status = 204)))]
pub async fn read_all(State(state): State<AppState>, auth: Auth) -> Result<StatusCode, ApiError> {
    reminders::read(&state.pool, auth.user_id, None).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(post, operation_id = "snooze_notification",
    path = "/api/v1/notifications/{id}/snooze", tag = "reminders", request_body = Snooze,
    params(("id" = Uuid, Path), ("Idempotency-Key" = Uuid, Header)),
    responses((status = 204),
              (status = 404, body = Problem, content_type = "application/problem+json")))]
pub async fn snooze(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    Keyed { op, body }: Keyed<Snooze>,
) -> Result<Saved, ApiError> {
    if !(1..=10_080).contains(&body.minutes) {
        return Err(ApiError::field("minutes", "Choose up to a week."));
    }
    reminders::snooze(&state.pool, auth.user_id, &op, id, body.minutes).await
}
