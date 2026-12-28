use axum::{Json, extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use super::validate;
use crate::{
    AppState,
    db::{
        self,
        sessions::{ACCESS_SECONDS, DeviceDetails},
        users::User,
    },
    error::{ApiError, Problem},
    extract::{Auth, ClientIp, ValidJson},
    security,
    services::accounts::{self, NewAccount, SignedIn},
};

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Device {
    /// The id the server returned last time, if the app still has it.
    pub id: Option<Uuid>,
    pub name: String,
    /// `macos`, `windows`, `linux`, `ios`, `android` or `other`.
    pub platform: String,
    pub app_version: String,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
    pub device: Device,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BootstrapRequest {
    /// The value of `BOOTSTRAP_TOKEN` on the server.
    pub setup_code: String,
    pub email: String,
    pub password: String,
    pub display_name: String,
    pub timezone: Option<String>,
    pub device: Device,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct RegisterRequest {
    pub email: String,
    pub password: String,
    pub display_name: String,
    pub timezone: Option<String>,
    pub device: Device,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct RefreshRequest {
    pub refresh_token: String,
}

/// Tokens go to the app's Rust core only, never to its web interface.
#[derive(Serialize, ToSchema)]
pub struct AuthResponse {
    pub access_token: String,
    /// Seconds until the access token stops working.
    pub expires_in: u32,
    pub refresh_token: String,
    pub device_id: Uuid,
    pub user: User,
}

impl From<SignedIn> for AuthResponse {
    fn from(value: SignedIn) -> Self {
        Self {
            access_token: value.access_token,
            expires_in: ACCESS_SECONDS,
            refresh_token: value.refresh_token,
            device_id: value.device_id,
            user: value.user,
        }
    }
}

fn device(input: &Device) -> Result<DeviceDetails<'_>, ApiError> {
    const PLATFORMS: [&str; 6] = ["macos", "windows", "linux", "ios", "android", "other"];
    if !PLATFORMS.contains(&input.platform.as_str()) {
        return Err(ApiError::field("device.platform", "Unknown platform."));
    }
    if input.app_version.len() > 32 {
        return Err(ApiError::field("device.app_version", "Too long."));
    }
    let name = input.name.trim();
    if !(1..=80).contains(&name.chars().count()) {
        return Err(ApiError::field("device.name", "Use 1 to 80 characters."));
    }
    Ok(DeviceDetails {
        id: input.id,
        name,
        platform: &input.platform,
        app_version: &input.app_version,
    })
}

fn limit_address(state: &AppState, ip: &ClientIp) -> Result<(), ApiError> {
    state
        .auth
        .by_address
        .hit(&ip.0)
        .map_err(ApiError::RateLimited)
}

/// Checks the fields shared by both ways of creating an account.
async fn prepare(
    email: &str,
    password: String,
    display_name: &str,
    timezone: Option<&str>,
) -> Result<(String, String, String, String), ApiError> {
    let email = validate::email(email)?;
    let display_name = validate::name("display_name", display_name)?;
    let timezone = validate::timezone(timezone.unwrap_or("Asia/Kolkata"))?;
    validate::new_password("password", &password)?;
    let hash = security::hash_password(password).await?;
    Ok((email, hash, display_name, timezone))
}

/// Create the first account, which becomes the administrator.
#[utoipa::path(post, path = "/api/v1/auth/bootstrap", tag = "auth", request_body = BootstrapRequest,
    responses((status = 200, body = AuthResponse),
              (status = 403, body = Problem, content_type = "application/problem+json"),
              (status = 409, body = Problem, content_type = "application/problem+json")))]
pub async fn bootstrap(
    State(state): State<AppState>,
    ip: ClientIp,
    ValidJson(input): ValidJson<BootstrapRequest>,
) -> Result<Json<AuthResponse>, ApiError> {
    limit_address(&state, &ip)?;
    let expected = state
        .auth
        .config
        .bootstrap_token
        .as_deref()
        .ok_or(ApiError::SetupDisabled)?;
    // Comparing hashes leaks nothing useful through timing.
    if security::token_hash(input.setup_code.trim()) != security::token_hash(expected) {
        return Err(ApiError::WrongSetupCode);
    }
    if db::users::any(&state.pool).await? {
        return Err(ApiError::AlreadySetUp);
    }
    let device = device(&input.device)?;
    let (email, hash, display_name, timezone) = prepare(
        &input.email,
        input.password,
        &input.display_name,
        input.timezone.as_deref(),
    )
    .await?;
    let account = NewAccount {
        email: &email,
        password_hash: &hash,
        display_name: &display_name,
        timezone: &timezone,
    };
    Ok(Json(
        accounts::create_first(&state.pool, account, device)
            .await?
            .into(),
    ))
}

/// Create another account, when the server allows it.
#[utoipa::path(post, path = "/api/v1/auth/register", tag = "auth", request_body = RegisterRequest,
    responses((status = 200, body = AuthResponse),
              (status = 403, body = Problem, content_type = "application/problem+json"),
              (status = 409, body = Problem, content_type = "application/problem+json")))]
pub async fn register(
    State(state): State<AppState>,
    ip: ClientIp,
    ValidJson(input): ValidJson<RegisterRequest>,
) -> Result<Json<AuthResponse>, ApiError> {
    limit_address(&state, &ip)?;
    // Before setup, only the setup code can create an account.
    if !state.auth.config.registration_enabled || !db::users::any(&state.pool).await? {
        return Err(ApiError::RegistrationClosed);
    }
    let device = device(&input.device)?;
    let (email, hash, display_name, timezone) = prepare(
        &input.email,
        input.password,
        &input.display_name,
        input.timezone.as_deref(),
    )
    .await?;
    let account = NewAccount {
        email: &email,
        password_hash: &hash,
        display_name: &display_name,
        timezone: &timezone,
    };
    Ok(Json(
        accounts::register(&state.pool, account, device)
            .await?
            .into(),
    ))
}

#[utoipa::path(post, path = "/api/v1/auth/login", tag = "auth", request_body = LoginRequest,
    responses((status = 200, body = AuthResponse),
              (status = 401, body = Problem, content_type = "application/problem+json"),
              (status = 429, body = Problem, content_type = "application/problem+json")))]
pub async fn login(
    State(state): State<AppState>,
    ip: ClientIp,
    ValidJson(input): ValidJson<LoginRequest>,
) -> Result<Json<AuthResponse>, ApiError> {
    limit_address(&state, &ip)?;
    let email = input.email.trim().to_lowercase();
    if email.len() > 254 || input.password.len() > 4 * validate::PASSWORD_MAX {
        return Err(ApiError::InvalidCredentials);
    }
    state
        .auth
        .by_account
        .hit(&email)
        .map_err(ApiError::RateLimited)?;
    let device = device(&input.device)?;

    let found = db::users::credentials(&state.pool, &email).await?;
    // Verify even when there is no such user, so both cases take as long.
    let hash = match &found {
        Some((_, hash)) => hash.clone(),
        None => state.auth.decoy_hash().await?,
    };
    let matches = security::verify_password(input.password, hash).await?;
    let Some((user_id, _)) = found.filter(|_| matches) else {
        return Err(ApiError::InvalidCredentials);
    };
    state.auth.by_account.clear(&email);
    Ok(Json(
        accounts::sign_in(&state.pool, user_id, device)
            .await?
            .into(),
    ))
}

#[utoipa::path(post, path = "/api/v1/auth/refresh", tag = "auth", request_body = RefreshRequest,
    responses((status = 200, body = AuthResponse),
              (status = 401, body = Problem, content_type = "application/problem+json")))]
pub async fn refresh(
    State(state): State<AppState>,
    ip: ClientIp,
    ValidJson(input): ValidJson<RefreshRequest>,
) -> Result<Json<AuthResponse>, ApiError> {
    limit_address(&state, &ip)?;
    Ok(Json(
        accounts::refresh(&state.pool, &input.refresh_token)
            .await?
            .into(),
    ))
}

/// Sign this device out.
#[utoipa::path(post, path = "/api/v1/auth/logout", tag = "auth",
    responses((status = 204),
              (status = 401, body = Problem, content_type = "application/problem+json")))]
pub async fn logout(State(state): State<AppState>, auth: Auth) -> Result<StatusCode, ApiError> {
    db::sessions::revoke(&state.pool, auth.session_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Sign every device out, including this one.
#[utoipa::path(post, path = "/api/v1/auth/logout-all", tag = "auth",
    responses((status = 204),
              (status = 401, body = Problem, content_type = "application/problem+json")))]
pub async fn logout_all(State(state): State<AppState>, auth: Auth) -> Result<StatusCode, ApiError> {
    db::sessions::revoke_all(&state.pool, auth.user_id, None).await?;
    Ok(StatusCode::NO_CONTENT)
}
