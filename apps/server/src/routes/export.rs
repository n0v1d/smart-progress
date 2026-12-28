//! Downloading your own data.

use axum::{
    extract::{Path, Query, State},
    http::header,
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use utoipa::IntoParams;
use uuid::Uuid;

use crate::{
    AppState,
    error::{ApiError, Problem},
    extract::Auth,
    services::export,
};

fn file(content_type: &'static str, body: impl IntoResponse) -> Response {
    ([(header::CONTENT_TYPE, content_type)], body).into_response()
}

#[utoipa::path(get, operation_id = "export_everything", path = "/api/v1/export", tag = "export",
    responses((status = 200, description = "A zip file", content_type = "application/zip", body = Vec<u8>),
              (status = 401, body = Problem, content_type = "application/problem+json")))]
pub async fn everything(State(state): State<AppState>, auth: Auth) -> Result<Response, ApiError> {
    let zip = export::everything(&state.pool, &state.upload_dir, auth.user_id).await?;
    Ok(file("application/zip", zip))
}

#[derive(Deserialize, IntoParams)]
#[serde(deny_unknown_fields)]
pub struct ExportQuery {
    /// `json` (the default) or `csv`.
    pub format: Option<String>,
}

#[utoipa::path(get, operation_id = "export_journey", path = "/api/v1/journeys/{id}/export",
    tag = "export", params(("id" = Uuid, Path), ExportQuery),
    responses((status = 200, description = "JSON or CSV", content_type = "text/csv", body = String),
              (status = 404, body = Problem, content_type = "application/problem+json")))]
pub async fn journey(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    Query(query): Query<ExportQuery>,
) -> Result<Response, ApiError> {
    match query.format.as_deref() {
        None | Some("json") => {
            let json = export::journey_json(&state.pool, auth.user_id, id).await?;
            Ok(file("application/json", json))
        }
        Some("csv") => {
            let csv = export::journey_csv(&state.pool, auth.user_id, id).await?;
            Ok(file("text/csv; charset=utf-8", csv))
        }
        Some(_) => Err(ApiError::field("format", "Use json or csv.")),
    }
}
