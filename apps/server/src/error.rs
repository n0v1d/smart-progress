use std::time::Duration;

use axum::{
    Json,
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Serialize;
use utoipa::ToSchema;

/// Error body in the `application/problem+json` format (RFC 9457).
#[derive(Debug, Serialize, ToSchema)]
pub struct Problem {
    pub status: u16,
    /// Stable machine-readable code, for example `database_unavailable`.
    pub code: &'static str,
    pub title: &'static str,
    /// Which fields were wrong, when the code is `validation_failed`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub errors: Vec<FieldError>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct FieldError {
    pub field: &'static str,
    pub message: &'static str,
}

#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("no such endpoint")]
    NotFound,
    #[error("database unavailable")]
    DatabaseUnavailable,
    #[error("the request body could not be read")]
    BadRequest,
    #[error("validation failed")]
    Invalid(Vec<FieldError>),
    #[error("not signed in")]
    NotSignedIn,
    #[error("wrong email or password")]
    InvalidCredentials,
    #[error("too many attempts")]
    RateLimited(Duration),
    #[error("the first account already exists")]
    AlreadySetUp,
    #[error("creating the first account is disabled")]
    SetupDisabled,
    #[error("wrong setup code")]
    WrongSetupCode,
    #[error("registration is closed")]
    RegistrationClosed,
    #[error("email already used")]
    EmailTaken,
    #[error("the Idempotency-Key header is missing")]
    MissingKey,
    #[error("an Idempotency-Key was reused for a different request")]
    KeyReused,
    #[error("changed somewhere else")]
    StaleRevision,
    #[error("that status change is not possible")]
    InvalidTransition,
    #[error("the task waits for another")]
    Blocked,
    #[error("too many journeys are active")]
    ActiveLimit,
    #[error("not enough points")]
    NotEnoughXp,
    #[error("a focus session is already running")]
    FocusRunning,
    /// The cause is logged and never sent to the client.
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    #[error("{0}")]
    Unexpected(String),
}

impl ApiError {
    pub fn field(field: &'static str, message: &'static str) -> Self {
        Self::Invalid(vec![FieldError { field, message }])
    }

    fn problem(&self) -> Problem {
        use StatusCode as S;
        let (status, code, title) = match self {
            Self::NotFound => (S::NOT_FOUND, "not_found", "Not found"),
            Self::DatabaseUnavailable => (
                S::SERVICE_UNAVAILABLE,
                "database_unavailable",
                "The database is unavailable",
            ),
            Self::BadRequest => (
                S::BAD_REQUEST,
                "invalid_request",
                "The server could not read the request",
            ),
            Self::Invalid(_) => (
                S::UNPROCESSABLE_ENTITY,
                "validation_failed",
                "Some fields are not valid",
            ),
            Self::NotSignedIn => (S::UNAUTHORIZED, "not_signed_in", "Sign in again"),
            Self::InvalidCredentials => (
                S::UNAUTHORIZED,
                "invalid_credentials",
                "Wrong email or password",
            ),
            Self::RateLimited(_) => (
                S::TOO_MANY_REQUESTS,
                "rate_limited",
                "Too many attempts. Wait a few minutes and try again",
            ),
            Self::AlreadySetUp => (
                S::CONFLICT,
                "already_set_up",
                "This server already has an account. Sign in instead",
            ),
            Self::SetupDisabled => (
                S::FORBIDDEN,
                "setup_disabled",
                "Set BOOTSTRAP_TOKEN on the server to create the first account",
            ),
            Self::WrongSetupCode => (S::FORBIDDEN, "wrong_setup_code", "Wrong setup code"),
            Self::RegistrationClosed => (
                S::FORBIDDEN,
                "registration_closed",
                "This server does not accept new accounts",
            ),
            Self::EmailTaken => (
                S::CONFLICT,
                "email_taken",
                "That email already has an account",
            ),
            Self::MissingKey => (
                S::BAD_REQUEST,
                "missing_idempotency_key",
                "The request needs an Idempotency-Key",
            ),
            Self::KeyReused => (
                S::UNPROCESSABLE_ENTITY,
                "idempotency_key_reused",
                "That request key was already used for something else",
            ),
            Self::StaleRevision => (
                S::CONFLICT,
                "stale_revision",
                "This was changed somewhere else. Check it and try again",
            ),
            Self::InvalidTransition => (
                S::CONFLICT,
                "invalid_transition",
                "The journey cannot move to that status",
            ),
            Self::Blocked => (
                S::CONFLICT,
                "task_blocked",
                "Finish what this task needs first",
            ),
            Self::ActiveLimit => (
                S::CONFLICT,
                "active_limit_reached",
                "You are at your limit of active journeys. Complete, pause or archive one first, or raise the limit in Preferences",
            ),
            Self::NotEnoughXp => (
                S::CONFLICT,
                "not_enough_xp",
                "You do not have enough points for that yet",
            ),
            Self::FocusRunning => (
                S::CONFLICT,
                "focus_running",
                "A focus session is already running. Stop it first",
            ),
            Self::Database(_) | Self::Unexpected(_) => (
                S::INTERNAL_SERVER_ERROR,
                "internal_error",
                "Something went wrong on the server",
            ),
        };
        Problem {
            status: status.as_u16(),
            code,
            title,
            errors: match self {
                Self::Invalid(errors) => errors.clone(),
                _ => Vec::new(),
            },
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        if matches!(self, Self::Database(_) | Self::Unexpected(_)) {
            tracing::error!(cause = %self, "request failed");
        }
        let problem = self.problem();
        let status =
            StatusCode::from_u16(problem.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        let mut response = (status, Json(problem)).into_response();
        let headers = response.headers_mut();
        headers.insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/problem+json"),
        );
        if let Self::RateLimited(wait) = self {
            headers.insert(
                header::RETRY_AFTER,
                HeaderValue::from(wait.as_secs().max(1)),
            );
        }
        response
    }
}
