//! Points, achievements and the shop.

use axum::{Json, extract::State, http::StatusCode};
use momentum_domain::shop::Item;
use serde::Deserialize;
use utoipa::ToSchema;

use crate::{
    AppState,
    error::{ApiError, Problem},
    extract::{Auth, Keyed},
    services::{
        progression::{self, Progression},
        write::Saved,
    },
};

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct NewPurchase {
    /// `streak_freeze`, `day_freeze`, `longer_break` or `extra_break`.
    pub item: String,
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

#[utoipa::path(post, operation_id = "buy", path = "/api/v1/purchases", tag = "progression",
    request_body = NewPurchase, params(("Idempotency-Key" = Uuid, Header)),
    responses((status = 204),
              (status = 409, body = Problem, content_type = "application/problem+json"),
              (status = 422, body = Problem, content_type = "application/problem+json")))]
pub async fn buy(
    State(state): State<AppState>,
    auth: Auth,
    Keyed { op, body }: Keyed<NewPurchase>,
) -> Result<Saved, ApiError> {
    let item = Item::from_code(&body.item)
        .ok_or_else(|| ApiError::field("item", "The shop does not sell that."))?;
    progression::buy(&state.pool, auth.user_id, &op, item).await
}
