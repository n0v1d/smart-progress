use axum::{Json, extract::State};
use serde::Serialize;
use utoipa::ToSchema;

use crate::{
    AppState, db,
    error::{ApiError, Problem},
};

#[derive(Debug, Serialize, ToSchema)]
pub struct Health {
    pub status: &'static str,
}

/// The process is running.
#[utoipa::path(get, path = "/health/live", tag = "system",
    responses((status = 200, body = Health)))]
pub async fn live() -> Json<Health> {
    Json(Health { status: "ok" })
}

/// The database is reachable and every migration has been applied.
#[utoipa::path(get, path = "/health/ready", tag = "system",
    responses((status = 200, body = Health),
              (status = 503, body = Problem, content_type = "application/problem+json")))]
pub async fn ready(State(state): State<AppState>) -> Result<Json<Health>, ApiError> {
    match db::is_ready(&state.pool).await {
        Ok(true) => Ok(Json(Health { status: "ok" })),
        Ok(false) => Err(ApiError::DatabaseUnavailable),
        Err(cause) => {
            tracing::warn!(%cause, "readiness check failed");
            Err(ApiError::DatabaseUnavailable)
        }
    }
}
