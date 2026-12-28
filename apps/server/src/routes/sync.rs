//! What a device asks to learn whether anything changed elsewhere.

use axum::{Json, extract::State};
use serde::Serialize;
use utoipa::ToSchema;

use crate::{AppState, error::ApiError, extract::Auth};

#[derive(Debug, Serialize, ToSchema)]
pub struct Cursor {
    /// Grows with every change to the user's journeys and work.
    pub cursor: i64,
}

#[utoipa::path(get, operation_id = "sync_cursor", path = "/api/v1/sync/cursor", tag = "sync",
    responses((status = 200, body = Cursor)))]
pub async fn cursor(State(state): State<AppState>, auth: Auth) -> Result<Json<Cursor>, ApiError> {
    let cursor = sqlx::query_scalar("SELECT change_counter FROM users WHERE id = $1")
        .bind(auth.user_id)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(Cursor { cursor }))
}
