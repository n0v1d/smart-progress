//! Today, the dashboard, the heatmap, one day, and days off.

use axum::{
    Json,
    extract::{Path, Query, State},
};
use chrono::NaiveDate;
use momentum_domain::days::Exception;
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::{
    AppState,
    error::{ApiError, Problem},
    extract::{Auth, Keyed, Operation},
    services::{
        daily::{self, Dashboard, DayView, Heatmap, HeatmapRequest, SetDays, TodayView},
        write::Saved,
    },
};

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct NewDaysOff {
    pub from: NaiveDate,
    pub to: NaiveDate,
    /// `rest`, `vacation` or `sick`.
    pub kind: String,
    /// Leave out for every journey.
    pub journey_id: Option<Uuid>,
    /// Required when `from` has passed.
    #[serde(default)]
    pub edit_history: bool,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct DaysOffRange {
    pub from: NaiveDate,
    pub to: NaiveDate,
    pub journey_id: Option<Uuid>,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Reschedule {
    pub from: NaiveDate,
    pub to: NaiveDate,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct HeatmapQuery {
    pub from: Option<NaiveDate>,
    pub to: Option<NaiveDate>,
    pub journey_id: Option<Uuid>,
    pub category: Option<String>,
}

#[utoipa::path(get, path = "/api/v1/today", tag = "daily",
    responses((status = 200, body = TodayView),
              (status = 401, body = Problem, content_type = "application/problem+json")))]
pub async fn today(State(state): State<AppState>, auth: Auth) -> Result<Json<TodayView>, ApiError> {
    Ok(Json(daily::today(&state.pool, auth.user_id).await?))
}

#[utoipa::path(get, path = "/api/v1/dashboard", tag = "daily",
    responses((status = 200, body = Dashboard),
              (status = 401, body = Problem, content_type = "application/problem+json")))]
pub async fn dashboard(
    State(state): State<AppState>,
    auth: Auth,
) -> Result<Json<Dashboard>, ApiError> {
    Ok(Json(daily::dashboard(&state.pool, auth.user_id).await?))
}

#[utoipa::path(get, path = "/api/v1/heatmap", tag = "daily", params(HeatmapQuery),
    responses((status = 200, body = Heatmap),
              (status = 404, body = Problem, content_type = "application/problem+json")))]
pub async fn heatmap(
    State(state): State<AppState>,
    auth: Auth,
    Query(query): Query<HeatmapQuery>,
) -> Result<Json<Heatmap>, ApiError> {
    let request = HeatmapRequest {
        from: query.from,
        to: query.to,
        journey_id: query.journey_id,
        category: query.category,
    };
    Ok(Json(
        daily::heatmap(&state.pool, auth.user_id, request).await?,
    ))
}

#[utoipa::path(get, path = "/api/v1/days/{date}", tag = "daily",
    params(("date" = NaiveDate, Path)),
    responses((status = 200, body = DayView)))]
pub async fn day(
    State(state): State<AppState>,
    auth: Auth,
    Path(date): Path<NaiveDate>,
) -> Result<Json<DayView>, ApiError> {
    Ok(Json(daily::day(&state.pool, auth.user_id, date).await?))
}

#[utoipa::path(post, path = "/api/v1/day-exceptions", tag = "daily", request_body = NewDaysOff,
    params(("Idempotency-Key" = Uuid, Header)),
    responses((status = 204),
              (status = 422, body = Problem, content_type = "application/problem+json")))]
pub async fn set_days(
    State(state): State<AppState>,
    auth: Auth,
    Keyed { op, body }: Keyed<NewDaysOff>,
) -> Result<Saved, ApiError> {
    let kind = Exception::from_name(&body.kind)
        .ok_or_else(|| ApiError::field("kind", "Choose rest, vacation or sick."))?;
    let request = SetDays {
        from: body.from,
        to: body.to,
        kind,
        journey_id: body.journey_id,
        edit_history: body.edit_history,
    };
    daily::set_days(&state.pool, auth.user_id, &op, request).await
}

#[utoipa::path(delete, path = "/api/v1/day-exceptions", tag = "daily",
    params(DaysOffRange, ("Idempotency-Key" = Uuid, Header)),
    responses((status = 204)))]
pub async fn clear_days(
    State(state): State<AppState>,
    auth: Auth,
    Query(range): Query<DaysOffRange>,
    op: Operation,
) -> Result<Saved, ApiError> {
    daily::clear_days(
        &state.pool,
        auth.user_id,
        &op,
        range.journey_id,
        range.from,
        range.to,
    )
    .await
}

#[utoipa::path(post, path = "/api/v1/journeys/{id}/reschedule", tag = "daily",
    request_body = Reschedule,
    params(("id" = Uuid, Path), ("Idempotency-Key" = Uuid, Header)),
    responses((status = 204),
              (status = 422, body = Problem, content_type = "application/problem+json")))]
pub async fn reschedule(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    Keyed { op, body }: Keyed<Reschedule>,
) -> Result<Saved, ApiError> {
    daily::reschedule(&state.pool, auth.user_id, &op, id, body.from, body.to).await
}
