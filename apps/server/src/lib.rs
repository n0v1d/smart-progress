pub mod config;
pub mod db;
pub mod error;
pub mod extract;
pub mod rate_limit;
pub mod routes;
pub mod security;
pub mod services;

use std::{path::PathBuf, sync::Arc, time::Duration};

use axum::{
    Json, Router,
    extract::DefaultBodyLimit,
    http::{HeaderValue, StatusCode, header},
    response::Response,
    routing::get,
};
use sqlx::PgPool;
use tokio::sync::OnceCell;
use tower_http::{
    catch_panic::CatchPanicLayer,
    request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer},
    timeout::TimeoutLayer,
    trace::TraceLayer,
};
use utoipa::OpenApi;
use utoipa_axum::{
    router::{OpenApiRouter, UtoipaMethodRouterExt},
    routes,
};

use crate::{config::AuthConfig, error::ApiError, rate_limit::RateLimiter};

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub auth: Arc<AuthState>,
    pub upload_dir: Arc<PathBuf>,
}

impl AppState {
    pub fn new(pool: PgPool, config: AuthConfig) -> Self {
        Self {
            pool,
            auth: Arc::new(AuthState {
                config,
                by_address: RateLimiter::new(30, Duration::from_secs(60)),
                by_account: RateLimiter::new(10, Duration::from_secs(15 * 60)),
                decoy: OnceCell::new(),
            }),
            upload_dir: Arc::new(PathBuf::from("data/uploads")),
        }
    }

    #[must_use]
    pub fn with_uploads(mut self, directory: PathBuf) -> Self {
        self.upload_dir = Arc::new(directory);
        self
    }
}

/// What sign-in needs besides the database.
pub struct AuthState {
    pub config: AuthConfig,
    /// Attempts per client address.
    pub by_address: RateLimiter,
    /// Password attempts per account.
    pub by_account: RateLimiter,
    decoy: OnceCell<String>,
}

impl AuthState {
    /// A real hash of an unknown password, checked when an email does not exist.
    pub async fn decoy_hash(&self) -> Result<String, ApiError> {
        self.decoy
            .get_or_try_init(|| async { security::hash_password(security::new_token()?).await })
            .await
            .cloned()
    }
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
        .routes(routes!(routes::auth::bootstrap))
        .routes(routes!(routes::auth::register))
        .routes(routes!(routes::auth::login))
        .routes(routes!(routes::auth::refresh))
        .routes(routes!(routes::auth::logout))
        .routes(routes!(routes::auth::logout_all))
        .routes(routes!(routes::me::show, routes::me::update))
        .routes(routes!(routes::me::change_password))
        .routes(routes!(routes::devices::list))
        .routes(routes!(routes::devices::rename, routes::devices::revoke))
        .routes(routes!(routes::journeys::list, routes::journeys::create))
        .routes(routes!(
            routes::journeys::show,
            routes::journeys::update,
            routes::journeys::delete
        ))
        .routes(routes!(routes::journeys::transition))
        .routes(routes!(routes::journeys::categories))
        .routes(routes!(routes::journeys::add_metric))
        .routes(routes!(routes::journeys::delete_metric))
        .routes(routes!(routes::progress::log))
        .routes(routes!(routes::progress::void))
        .routes(routes!(routes::progress::history))
        .routes(routes!(routes::files::upload))
        .routes(routes!(routes::files::download))
        .routes(routes!(routes::daily::today))
        .routes(routes!(routes::daily::dashboard))
        .routes(routes!(routes::daily::heatmap))
        .routes(routes!(routes::daily::day))
        .routes(routes!(routes::daily::set_days, routes::daily::clear_days))
        .routes(routes!(routes::daily::reschedule))
        .routes(routes!(routes::projects::tasks, routes::projects::add_task))
        .routes(routes!(
            routes::projects::update_task,
            routes::projects::delete_task
        ))
        .routes(routes!(routes::projects::complete_task))
        .routes(routes!(
            routes::projects::milestones,
            routes::projects::add_milestone
        ))
        .routes(routes!(
            routes::projects::update_milestone,
            routes::projects::delete_milestone
        ))
        .routes(routes!(routes::ideas::list, routes::ideas::create))
        .routes(routes!(routes::ideas::update))
        .routes(routes!(routes::ideas::start))
        .routes(routes!(routes::focus::current))
        .routes(routes!(routes::focus::list, routes::focus::start))
        .routes(routes!(routes::focus::correct, routes::focus::delete))
        .routes(routes!(routes::focus::record))
        .routes(routes!(routes::focus::pause))
        .routes(routes!(routes::focus::resume))
        .routes(routes!(routes::focus::stop))
        .routes(routes!(routes::journal::list, routes::journal::create))
        .routes(routes!(routes::journal::update, routes::journal::delete))
        // Room for one attachment as base64; everything else stays small.
        .routes(routes!(routes::journal::add_file).layer(DefaultBodyLimit::max(8 * 1024 * 1024)))
        .routes(routes!(routes::journal::remove_file))
        .routes(routes!(routes::journal::file))
        .routes(routes!(routes::journal::timeline))
        .routes(routes!(routes::progression::show))
        .routes(routes!(routes::progression::seen))
        .routes(routes!(routes::progression::buy))
        .routes(routes!(routes::reminders::show, routes::reminders::save))
        .routes(routes!(
            routes::reminders::set_journey,
            routes::reminders::remove_journey
        ))
        .routes(routes!(routes::reminders::inbox))
        .routes(routes!(routes::reminders::deliver))
        .routes(routes!(routes::reminders::shown))
        .routes(routes!(routes::reminders::read))
        .routes(routes!(routes::reminders::read_all))
        .routes(routes!(routes::reminders::snooze))
        .routes(routes!(routes::sync::cursor))
        .routes(routes!(routes::export::everything))
        .routes(routes!(routes::export::journey))
        .routes(routes!(routes::reports::show))
        .routes(routes!(routes::reports::forecast))
}

/// Answers hold personal data, so nothing between the server and the app (such
/// as a CDN) may keep a copy, and no client may guess a different type.
async fn harden(mut response: Response) -> Response {
    let headers = response.headers_mut();
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    response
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
        .layer(axum::middleware::map_response(harden))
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
