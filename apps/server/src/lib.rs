pub mod config;
pub mod db;
pub mod error;
pub mod routes;

use std::time::Duration;

use axum::{Json, Router, extract::DefaultBodyLimit, http::StatusCode, routing::get};
use sqlx::PgPool;
use tower_http::{
    catch_panic::CatchPanicLayer,
    request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer},
    timeout::TimeoutLayer,
    trace::TraceLayer,
};
use utoipa::OpenApi;
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::error::ApiError;

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
}

#[derive(OpenApi)]
#[openapi(info(title = "Momentum API", license(name = "Proprietary")))]
struct ApiDoc;

/// Every documented route. Used both to serve requests and to print the schema.
fn api() -> OpenApiRouter<AppState> {
    OpenApiRouter::with_openapi(ApiDoc::openapi())
        .routes(routes!(routes::health::live))
        .routes(routes!(routes::health::ready))
        .routes(routes!(routes::meta::meta))
}

/// The OpenAPI document as formatted JSON.
pub fn openapi_json() -> anyhow::Result<String> {
    let (_, spec) = api().split_for_parts();
    Ok(spec.to_pretty_json()?)
}

pub fn app(state: AppState) -> Router {
    let (router, spec) = api().split_for_parts();

    router
        .route(
            "/api/openapi.json",
            get(move || std::future::ready(Json(spec.clone()))),
        )
        .fallback(|| async { ApiError::NotFound })
        // Layers run bottom to top for requests: the id is set first, so logs carry it.
        .layer(CatchPanicLayer::new())
        .layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            Duration::from_secs(30),
        ))
        .layer(DefaultBodyLimit::max(1024 * 1024))
        .layer(PropagateRequestIdLayer::x_request_id())
        .layer(TraceLayer::new_for_http().make_span_with(
            |request: &axum::http::Request<axum::body::Body>| {
                tracing::info_span!(
                    "request",
                    method = %request.method(),
                    path = %request.uri().path(),
                    request_id = request
                        .headers()
                        .get("x-request-id")
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or("-"),
                )
            },
        ))
        .layer(SetRequestIdLayer::x_request_id(MakeRequestUuid))
        .with_state(state)
}
