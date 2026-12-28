//! Reports and predictions.

use axum::{
    Json,
    extract::{Path, Query, State},
};
use chrono::NaiveDate;
use momentum_domain::reports::Period;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::{
    AppState,
    error::{ApiError, Problem},
    extract::Auth,
    services::reports::{self, JourneyForecast, Report},
};

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ReportQuery {
    /// `day`, `week`, `month` or `year`.
    pub period: String,
    /// Any day in the period. Today if left out.
    pub date: Option<NaiveDate>,
}

#[derive(Serialize, ToSchema)]
pub struct Prediction {
    /// Empty when there is nothing to predict.
    pub forecast: Option<JourneyForecast>,
}

#[utoipa::path(get, operation_id = "show_report", path = "/api/v1/reports", tag = "reports",
    params(ReportQuery),
    responses((status = 200, body = Report),
              (status = 422, body = Problem, content_type = "application/problem+json")))]
pub async fn show(
    State(state): State<AppState>,
    auth: Auth,
    Query(query): Query<ReportQuery>,
) -> Result<Json<Report>, ApiError> {
    let period = Period::from_name(&query.period)
        .ok_or_else(|| ApiError::field("period", "Choose day, week, month or year."))?;
    Ok(Json(
        reports::report(&state.pool, auth.user_id, period, query.period, query.date).await?,
    ))
}

#[utoipa::path(get, operation_id = "journey_forecast", path = "/api/v1/journeys/{id}/forecast",
    tag = "reports", params(("id" = Uuid, Path)),
    responses((status = 200, body = Prediction),
              (status = 404, body = Problem, content_type = "application/problem+json")))]
pub async fn forecast(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
) -> Result<Json<Prediction>, ApiError> {
    Ok(Json(Prediction {
        forecast: reports::forecast_of(&state.pool, auth.user_id, id).await?,
    }))
}
