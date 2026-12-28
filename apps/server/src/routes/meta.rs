use axum::{Json, extract::State};
use serde::Serialize;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    AppState, db,
    error::{ApiError, Problem},
};

/// Bumped only for changes that break older clients.
pub const API_VERSION: u32 = 1;
/// Oldest desktop app this server still supports.
pub const MIN_CLIENT_VERSION: &str = "0.1.0";

#[derive(Debug, Serialize, ToSchema)]
pub struct Meta {
    /// Always `momentum`, so a client can tell it reached the right kind of server.
    pub service: &'static str,
    /// Stable id of this installation.
    pub instance_id: Uuid,
    pub server_version: &'static str,
    pub api_version: u32,
    pub min_client_version: &'static str,
}

/// Version and compatibility information. Needs no sign-in.
#[utoipa::path(get, path = "/api/v1/meta", tag = "system",
    responses((status = 200, body = Meta),
              (status = 500, body = Problem, content_type = "application/problem+json")))]
pub async fn meta(State(state): State<AppState>) -> Result<Json<Meta>, ApiError> {
    Ok(Json(Meta {
        service: "momentum",
        instance_id: db::instance_id(&state.pool).await?,
        server_version: env!("CARGO_PKG_VERSION"),
        api_version: API_VERSION,
        min_client_version: MIN_CLIENT_VERSION,
    }))
}
