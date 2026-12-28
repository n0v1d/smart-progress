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
}

#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("no such endpoint")]
    NotFound,
    #[error("database unavailable")]
    DatabaseUnavailable,
    /// The cause is logged and never sent to the client.
    #[error(transparent)]
    Internal(#[from] sqlx::Error),
}

impl ApiError {
    fn problem(&self) -> Problem {
        let (status, code, title) = match self {
            Self::NotFound => (StatusCode::NOT_FOUND, "not_found", "Not found"),
            Self::DatabaseUnavailable => (
                StatusCode::SERVICE_UNAVAILABLE,
                "database_unavailable",
                "The database is unavailable",
            ),
            Self::Internal(_) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                "Something went wrong on the server",
            ),
        };
        Problem {
            status: status.as_u16(),
            code,
            title,
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        if let Self::Internal(cause) = &self {
            tracing::error!(%cause, "request failed");
        }
        let problem = self.problem();
        let status =
            StatusCode::from_u16(problem.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        let mut response = (status, Json(problem)).into_response();
        response.headers_mut().insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/problem+json"),
        );
        response
    }
}
