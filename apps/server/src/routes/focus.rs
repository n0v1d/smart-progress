//! Focus timer endpoints. Shapes are checked here; rules live in the service.

use axum::{
    Json,
    extract::{Path, Query, State},
};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::validate;
use crate::{
    AppState,
    error::{ApiError, Problem},
    extract::{Auth, Keyed, Operation},
    services::{
        focus::{self, Change, CurrentFocus, FocusList, FocusSession, Recorded, Start},
        write::Saved,
    },
};

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct StartFocus {
    pub journey_id: Option<Uuid>,
    pub task_id: Option<Uuid>,
    /// `pomodoro`, `countdown` or `stopwatch`.
    pub mode: String,
    /// Required unless the mode is `stopwatch`: 1 to 720.
    pub planned_minutes: Option<i32>,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct StopFocus {
    pub note: Option<String>,
    /// When it stopped, if that was while offline.
    pub at: Option<DateTime<Utc>>,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct At {
    /// When it happened, if that was while offline.
    pub at: Option<DateTime<Utc>>,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct RecordFocus {
    pub id: Uuid,
    pub journey_id: Option<Uuid>,
    pub task_id: Option<Uuid>,
    pub mode: String,
    pub planned_minutes: Option<i32>,
    pub started_at: DateTime<Utc>,
    pub ended_at: DateTime<Utc>,
    pub paused_seconds: i32,
    pub note: String,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CorrectFocus {
    pub base_revision: i64,
    /// 0 to 720.
    pub minutes: i64,
    pub note: String,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct FocusQuery {
    pub journey_id: Option<Uuid>,
}

fn note(text: &str) -> Result<String, ApiError> {
    validate::text(
        "note",
        text,
        0,
        2000,
        "Keep the note under 2000 characters.",
    )
}

fn length(mode: String, minutes: Option<i32>) -> Result<(String, Option<i32>), ApiError> {
    let mode = validate::choice("mode", mode, &["pomodoro", "countdown", "stopwatch"])?;
    let planned_s = match (mode.as_str(), minutes) {
        ("stopwatch", None) => None,
        ("stopwatch", Some(_)) | (_, None) => {
            return Err(ApiError::field(
                "planned_minutes",
                "A stopwatch has no length; the other timers need one.",
            ));
        }
        (_, Some(minutes)) if (1..=720).contains(&minutes) => Some(minutes * 60),
        _ => {
            return Err(ApiError::field(
                "planned_minutes",
                "Choose 1 to 720 minutes.",
            ));
        }
    };
    Ok((mode, planned_s))
}

#[utoipa::path(post, operation_id = "record_focus", path = "/api/v1/focus-sessions/record",
    tag = "focus", request_body = RecordFocus, params(("Idempotency-Key" = Uuid, Header)),
    responses((status = 201, body = FocusSession),
              (status = 422, body = Problem, content_type = "application/problem+json")))]
pub async fn record(
    State(state): State<AppState>,
    auth: Auth,
    Keyed { op, body }: Keyed<RecordFocus>,
) -> Result<Saved, ApiError> {
    let (mode, planned_s) = length(body.mode, body.planned_minutes)?;
    let input = Recorded {
        id: body.id,
        start: Start {
            journey_id: body.journey_id,
            task_id: body.task_id,
            mode,
            planned_s,
        },
        started_at: body.started_at,
        ended_at: body.ended_at,
        paused_s: body.paused_seconds,
        note: note(&body.note)?,
    };
    focus::record(&state.pool, auth.user_id, &op, input).await
}

#[utoipa::path(get, operation_id = "current_focus", path = "/api/v1/focus-sessions/current",
    tag = "focus", responses((status = 200, body = CurrentFocus)))]
pub async fn current(
    State(state): State<AppState>,
    auth: Auth,
) -> Result<Json<CurrentFocus>, ApiError> {
    Ok(Json(focus::current(&state.pool, auth.user_id).await?))
}

#[utoipa::path(get, operation_id = "list_focus", path = "/api/v1/focus-sessions", tag = "focus",
    params(FocusQuery), responses((status = 200, body = FocusList)))]
pub async fn list(
    State(state): State<AppState>,
    auth: Auth,
    Query(query): Query<FocusQuery>,
) -> Result<Json<FocusList>, ApiError> {
    Ok(Json(
        focus::list(&state.pool, auth.user_id, query.journey_id).await?,
    ))
}

#[utoipa::path(post, operation_id = "start_focus", path = "/api/v1/focus-sessions", tag = "focus",
    request_body = StartFocus, params(("Idempotency-Key" = Uuid, Header)),
    responses((status = 201, body = FocusSession),
              (status = 409, body = Problem, content_type = "application/problem+json")))]
pub async fn start(
    State(state): State<AppState>,
    auth: Auth,
    Keyed { op, body }: Keyed<StartFocus>,
) -> Result<Saved, ApiError> {
    let (mode, planned_s) = length(body.mode, body.planned_minutes)?;
    let input = Start {
        journey_id: body.journey_id,
        task_id: body.task_id,
        mode,
        planned_s,
    };
    focus::start(&state.pool, auth.user_id, &op, input).await
}

#[utoipa::path(post, operation_id = "pause_focus", path = "/api/v1/focus-sessions/{id}/pause",
    tag = "focus", params(("id" = Uuid, Path), At, ("Idempotency-Key" = Uuid, Header)),
    responses((status = 200, body = FocusSession),
              (status = 404, body = Problem, content_type = "application/problem+json")))]
pub async fn pause(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    Query(query): Query<At>,
    op: Operation,
) -> Result<Saved, ApiError> {
    focus::change(&state.pool, auth.user_id, &op, id, Change::Pause, query.at).await
}

#[utoipa::path(post, operation_id = "resume_focus", path = "/api/v1/focus-sessions/{id}/resume",
    tag = "focus", params(("id" = Uuid, Path), At, ("Idempotency-Key" = Uuid, Header)),
    responses((status = 200, body = FocusSession),
              (status = 404, body = Problem, content_type = "application/problem+json")))]
pub async fn resume(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    Query(query): Query<At>,
    op: Operation,
) -> Result<Saved, ApiError> {
    focus::change(&state.pool, auth.user_id, &op, id, Change::Resume, query.at).await
}

#[utoipa::path(post, operation_id = "stop_focus", path = "/api/v1/focus-sessions/{id}/stop",
    tag = "focus", request_body = StopFocus,
    params(("id" = Uuid, Path), ("Idempotency-Key" = Uuid, Header)),
    responses((status = 200, body = FocusSession),
              (status = 404, body = Problem, content_type = "application/problem+json")))]
pub async fn stop(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    Keyed { op, body }: Keyed<StopFocus>,
) -> Result<Saved, ApiError> {
    let note = body.note.as_deref().map(note).transpose()?;
    focus::change(
        &state.pool,
        auth.user_id,
        &op,
        id,
        Change::Stop { note },
        body.at,
    )
    .await
}

#[utoipa::path(put, operation_id = "correct_focus", path = "/api/v1/focus-sessions/{id}",
    tag = "focus", request_body = CorrectFocus,
    params(("id" = Uuid, Path), ("Idempotency-Key" = Uuid, Header)),
    responses((status = 200, body = FocusSession),
              (status = 409, body = Problem, content_type = "application/problem+json")))]
pub async fn correct(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    Keyed { op, body }: Keyed<CorrectFocus>,
) -> Result<Saved, ApiError> {
    if !(0..=720).contains(&body.minutes) {
        return Err(ApiError::field("minutes", "Choose 0 to 720 minutes."));
    }
    let note = note(&body.note)?;
    focus::correct(
        &state.pool,
        auth.user_id,
        &op,
        id,
        body.base_revision,
        body.minutes,
        note,
    )
    .await
}

#[utoipa::path(delete, operation_id = "delete_focus", path = "/api/v1/focus-sessions/{id}",
    tag = "focus", params(("id" = Uuid, Path), ("Idempotency-Key" = Uuid, Header)),
    responses((status = 204),
              (status = 404, body = Problem, content_type = "application/problem+json")))]
pub async fn delete(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    op: Operation,
) -> Result<Saved, ApiError> {
    focus::delete(&state.pool, auth.user_id, &op, id).await
}
