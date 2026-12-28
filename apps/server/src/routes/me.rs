use axum::{Json, extract::State, http::StatusCode};
use serde::Deserialize;
use utoipa::ToSchema;

use super::validate;
use crate::{
    AppState,
    db::users::{self, Changes, User},
    error::{ApiError, Problem},
    extract::{Auth, ValidJson},
    security,
    services::accounts,
};

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateMe {
    pub display_name: Option<String>,
    pub timezone: Option<String>,
    pub week_start: Option<i16>,
    pub working_days: Option<i16>,
    pub active_limit: Option<i16>,
    /// 0 to 10.
    pub freezes_per_month: Option<i16>,
    pub theme: Option<String>,
    pub gamification: Option<bool>,
    /// Send `true` when the preferences step of onboarding is finished.
    pub onboarding_complete: Option<bool>,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangePassword {
    pub current_password: String,
    pub new_password: String,
}

#[utoipa::path(get, path = "/api/v1/me", tag = "account",
    responses((status = 200, body = User),
              (status = 401, body = Problem, content_type = "application/problem+json")))]
pub async fn show(State(state): State<AppState>, auth: Auth) -> Result<Json<User>, ApiError> {
    Ok(Json(users::get(&state.pool, auth.user_id).await?))
}

#[utoipa::path(patch, path = "/api/v1/me", tag = "account", request_body = UpdateMe,
    responses((status = 200, body = User),
              (status = 401, body = Problem, content_type = "application/problem+json"),
              (status = 422, body = Problem, content_type = "application/problem+json")))]
pub async fn update(
    State(state): State<AppState>,
    auth: Auth,
    ValidJson(input): ValidJson<UpdateMe>,
) -> Result<Json<User>, ApiError> {
    let within = |value: Option<i16>, range: std::ops::RangeInclusive<i16>, field, message| {
        if value.is_some_and(|v| !range.contains(&v)) {
            Err(ApiError::field(field, message))
        } else {
            Ok(value)
        }
    };
    if input
        .theme
        .as_deref()
        .is_some_and(|t| !["system", "light", "dark"].contains(&t))
    {
        return Err(ApiError::field("theme", "Unknown theme."));
    }
    let changes = Changes {
        display_name: input
            .display_name
            .as_deref()
            .map(|v| validate::name("display_name", v))
            .transpose()?,
        timezone: input
            .timezone
            .as_deref()
            .map(validate::timezone)
            .transpose()?,
        week_start: within(input.week_start, 1..=7, "week_start", "Choose a day.")?,
        working_days: within(
            input.working_days,
            1..=127,
            "working_days",
            "Choose at least one day.",
        )?,
        active_limit: within(
            input.active_limit,
            1..=50,
            "active_limit",
            "Choose between 1 and 50.",
        )?,
        freezes_per_month: within(
            input.freezes_per_month,
            0..=10,
            "freezes_per_month",
            "Choose between 0 and 10.",
        )?,
        theme: input.theme,
        gamification: input.gamification,
        onboarding_complete: input.onboarding_complete == Some(true),
    };
    Ok(Json(
        users::update(&state.pool, auth.user_id, &changes).await?,
    ))
}

/// Changes the password and signs out every other device.
#[utoipa::path(post, path = "/api/v1/me/password", tag = "account", request_body = ChangePassword,
    responses((status = 204),
              (status = 401, body = Problem, content_type = "application/problem+json"),
              (status = 422, body = Problem, content_type = "application/problem+json")))]
pub async fn change_password(
    State(state): State<AppState>,
    auth: Auth,
    ValidJson(input): ValidJson<ChangePassword>,
) -> Result<StatusCode, ApiError> {
    let key = auth.user_id.to_string();
    state
        .auth
        .by_account
        .hit(&key)
        .map_err(ApiError::RateLimited)?;
    validate::new_password("new_password", &input.new_password)?;
    let stored = users::password_hash(&state.pool, auth.user_id).await?;
    if !security::verify_password(input.current_password, stored).await? {
        // Not a 401: the session is fine, only this field is wrong.
        return Err(ApiError::field("current_password", "Wrong password."));
    }
    state.auth.by_account.clear(&key);
    let hash = security::hash_password(input.new_password).await?;
    accounts::change_password(&state.pool, auth.user_id, Some(auth.session_id), &hash).await?;
    Ok(StatusCode::NO_CONTENT)
}
