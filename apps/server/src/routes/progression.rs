//! Points, achievements and rewards.

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::Deserialize;
use utoipa::ToSchema;
use uuid::Uuid;

use super::validate;
use crate::{
    AppState,
    error::{ApiError, Problem},
    extract::{Auth, Keyed, Operation},
    services::{
        progression::{self, Progression, Reward},
        write::Saved,
    },
};

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct NewReward {
    pub title: String,
    /// Its price in points.
    pub cost: i32,
}

#[utoipa::path(get, operation_id = "show_progression", path = "/api/v1/progression",
    tag = "progression", responses((status = 200, body = Progression)))]
pub async fn show(
    State(state): State<AppState>,
    auth: Auth,
) -> Result<Json<Progression>, ApiError> {
    Ok(Json(progression::show(&state.pool, auth.user_id).await?))
}

#[utoipa::path(post, operation_id = "celebrate", path = "/api/v1/progression/seen",
    tag = "progression", responses((status = 204)))]
pub async fn seen(State(state): State<AppState>, auth: Auth) -> Result<StatusCode, ApiError> {
    progression::seen(&state.pool, auth.user_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(post, operation_id = "add_reward", path = "/api/v1/rewards", tag = "progression",
    request_body = NewReward, params(("Idempotency-Key" = Uuid, Header)),
    responses((status = 201, body = Reward),
              (status = 422, body = Problem, content_type = "application/problem+json")))]
pub async fn add_reward(
    State(state): State<AppState>,
    auth: Auth,
    Keyed { op, body }: Keyed<NewReward>,
) -> Result<Saved, ApiError> {
    let title = validate::text("title", &body.title, 1, 120, "Name your reward.")?;
    if !(1..=1_000_000).contains(&body.cost) {
        return Err(ApiError::field("cost", "Choose 1 to 1,000,000 points."));
    }
    progression::add_reward(&state.pool, auth.user_id, &op, title, body.cost).await
}

#[utoipa::path(post, operation_id = "claim_reward", path = "/api/v1/rewards/{id}/claim",
    tag = "progression", params(("id" = Uuid, Path), ("Idempotency-Key" = Uuid, Header)),
    responses((status = 200, body = Reward),
              (status = 409, body = Problem, content_type = "application/problem+json")))]
pub async fn claim_reward(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    op: Operation,
) -> Result<Saved, ApiError> {
    progression::claim_reward(&state.pool, auth.user_id, &op, id).await
}

#[utoipa::path(delete, operation_id = "delete_reward", path = "/api/v1/rewards/{id}",
    tag = "progression", params(("id" = Uuid, Path), ("Idempotency-Key" = Uuid, Header)),
    responses((status = 204),
              (status = 404, body = Problem, content_type = "application/problem+json")))]
pub async fn delete_reward(
    State(state): State<AppState>,
    auth: Auth,
    Path(id): Path<Uuid>,
    op: Operation,
) -> Result<Saved, ApiError> {
    progression::delete_reward(&state.pool, auth.user_id, &op, id).await
}
