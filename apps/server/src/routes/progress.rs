//! Progress endpoints.

use axum::{
    Json,
    extract::{Path, Query, State},
};
use chrono::{DateTime, NaiveDate, Utc};
use momentum_domain::events::Kind;
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::validate;
use crate::{
    AppState,
    error::{ApiError, Problem},
    extract::{Auth, Keyed, Operation},
    services::{
        journeys::Journey,
        progress::{self, Entry, HistoryPage, Logged},
        write::Saved,
    },
};

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct NewEvent {
    /// Chosen by the app, so it can name the entry before the server answers.
    pub id: Uuid,
    pub metric_id: Uuid,
    /// `add`, `set` or `correct`.
    pub kind: String,
    pub amount: String,
    /// Now, when left out.
    pub occurred_at: Option<DateTime<Utc>>,
    /// Instead of `occurred_at`: the day the work was done, for something
    /// logged late. Only for `add`, up to a year back.
    pub on: Option<NaiveDate>,
    #[serde(default)]
    pub note: String,
    /// The metric's revision. Required for `set` and `correct`.
    pub base_revision: Option<i64>,
    /// Set when editing history: the entry to replace.
    pub replaces_id: Option<Uuid>,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct Page {
    pub cursor: Option<Uuid>,
    /// 1 to 200, 50 when left out.
    pub limit: Option<usize>,
}

#[utoipa::path(post, path = "/api/v1/progress-events", tag = "progress", request_body = NewEvent,
    params(("Idempotency-Key" = Uuid, Header)),
    responses((status = 201, body = Logged),
              (status = 409, body = Problem, content_type = "application/problem+json"),
              (status = 422, body = Problem, content_type = "application/problem+json")))]
pub async fn log(
    State(state): State<AppState>,
    auth: Auth,
    Keyed { op, body }: Keyed<NewEvent>,
) -> Result<Saved, ApiError> {
    let entry = Entry {
        id: body.id,
        metric_id: body.metric_id,
        kind: Kind::from_name(&body.kind)
            .ok_or_else(|| ApiError::field("kind", "Unknown kind of entry."))?,
        amount: validate::decimal("amount", &body.amount)?,
        occurred_at: body.occurred_at,
        on: body.on,
        note: validate::text("note", &body.note, 0, 500, "That is too long.")?,
        base_revision: body.base_revision,
        replaces_id: body.replaces_id,
    };
    progress::record(&state.pool, auth.user_id, &op, entry).await
}

/// Undo. The entry stays in the history and stops counting.
#[utoipa::path(post, path = "/api/v1/progress-events/{id}/void", tag = "progress",
    params(("id" = Uuid, Path), ("Idempotency-Key" = Uuid, Header)),
    responses((status = 200, body = Journey),
              (status = 404, body = Problem, content_type = "application/problem+json")))]
pub async fn void(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    op: Operation,
) -> Result<Saved, ApiError> {
    progress::void(&state.pool, auth.user_id, &op, id).await
}

#[utoipa::path(get, path = "/api/v1/journeys/{id}/history", tag = "progress",
    params(("id" = Uuid, Path), Page),
    responses((status = 200, body = HistoryPage),
              (status = 404, body = Problem, content_type = "application/problem+json")))]
pub async fn history(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    Query(page): Query<Page>,
) -> Result<Json<HistoryPage>, ApiError> {
    let limit = page.limit.unwrap_or(50).clamp(1, 200);
    Ok(Json(
        progress::history(&state.pool, auth.user_id, id, page.cursor, limit).await?,
    ))
}
