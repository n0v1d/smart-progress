//! Needs a PostgreSQL server in DATABASE_URL. `sqlx::test` creates a fresh,
//! migrated database for each test.

// `allow-unwrap-in-tests` does not reach helper functions in this folder.
#![allow(clippy::unwrap_used)]

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use http_body_util::BodyExt;
use momentum_server::{AppState, app, config::AuthConfig, db, openapi_json};
use serde_json::Value;
use sqlx::{PgPool, postgres::PgPoolOptions};
use tower::ServiceExt;

async fn get(app: Router, path: &str) -> (StatusCode, axum::http::HeaderMap, Value) {
    let response = app
        .oneshot(Request::get(path).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, headers, serde_json::from_slice(&bytes).unwrap())
}

fn state(pool: PgPool) -> AppState {
    AppState::new(pool, AuthConfig::default())
}

/// A pool pointing at a port where nothing listens.
fn unreachable_pool() -> PgPool {
    PgPoolOptions::new()
        .acquire_timeout(std::time::Duration::from_millis(300))
        .connect_lazy("postgres://nobody:nothing@127.0.0.1:1/none")
        .unwrap()
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn ready_when_migrated(pool: PgPool) {
    let (status, _, body) = get(app(state(pool)), "/health/ready").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "ok");
}

#[sqlx::test(migrations = false)]
async fn not_ready_before_migrations(pool: PgPool) {
    let (status, _, body) = get(app(state(pool)), "/health/ready").await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["code"], "database_unavailable");
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn meta_has_a_stable_instance_id(pool: PgPool) {
    let (status, _, first) = get(app(state(pool.clone())), "/api/v1/meta").await;
    let (_, _, second) = get(app(state(pool)), "/api/v1/meta").await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(first["service"], "momentum");
    assert_eq!(first["api_version"], 1);
    assert_eq!(first["instance_id"], second["instance_id"]);
}

#[tokio::test]
async fn live_does_not_need_the_database() {
    let pool = unreachable_pool();
    let (status, headers, _) = get(app(state(pool)), "/health/live").await;
    assert_eq!(status, StatusCode::OK);
    assert!(headers.contains_key("x-request-id"));
}

#[tokio::test]
async fn database_failures_do_not_leak_details() {
    let pool = unreachable_pool();
    let (status, _, body) = get(app(state(pool)), "/api/v1/meta").await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(body["code"], "internal_error");
    assert!(!body.to_string().contains("127.0.0.1"));
}

#[tokio::test]
async fn unknown_paths_return_a_problem_document() {
    let pool = unreachable_pool();
    let (status, headers, body) = get(app(state(pool)), "/api/v1/nope").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(headers[header::CONTENT_TYPE], "application/problem+json");
    assert_eq!(body["code"], "not_found");
}

#[test]
fn schema_lists_every_route() {
    let spec: Value = serde_json::from_str(&openapi_json().unwrap()).unwrap();
    for (method, path) in [
        ("get", "/health/live"),
        ("get", "/health/ready"),
        ("get", "/api/v1/meta"),
        ("post", "/api/v1/auth/bootstrap"),
        ("post", "/api/v1/auth/register"),
        ("post", "/api/v1/auth/login"),
        ("post", "/api/v1/auth/refresh"),
        ("post", "/api/v1/auth/logout"),
        ("post", "/api/v1/auth/logout-all"),
        ("get", "/api/v1/me"),
        ("patch", "/api/v1/me"),
        ("post", "/api/v1/me/password"),
        ("get", "/api/v1/devices"),
        ("patch", "/api/v1/devices/{id}"),
        ("delete", "/api/v1/devices/{id}"),
    ] {
        assert!(
            spec["paths"][path][method].is_object(),
            "missing {method} {path}"
        );
    }
}

/// The only endpoints a stranger may call. Anything new must need a token, or
/// be added here on purpose.
const PUBLIC: [&str; 7] = [
    "/health/live",
    "/health/ready",
    "/api/v1/meta",
    "/api/v1/auth/bootstrap",
    "/api/v1/auth/register",
    "/api/v1/auth/login",
    "/api/v1/auth/refresh",
];

#[sqlx::test]
async fn every_other_endpoint_needs_a_token(pool: PgPool) {
    let spec: Value = serde_json::from_str(&momentum_server::openapi_json().unwrap()).unwrap();
    let app = app(state(pool));
    let mut checked = 0;
    for (route, operations) in spec["paths"].as_object().unwrap() {
        if PUBLIC.contains(&route.as_str()) {
            continue;
        }
        let path = route
            .split('/')
            .map(|part| {
                if part.starts_with('{') {
                    // Any well-formed id, date or name.
                    match part {
                        "{date}" => "2026-12-28".to_owned(),
                        _ => uuid::Uuid::now_v7().to_string(),
                    }
                } else {
                    part.to_owned()
                }
            })
            .collect::<Vec<_>>()
            .join("/");
        for method in ["get", "put", "post", "patch", "delete"] {
            if operations.get(method).is_none() {
                continue;
            }
            // Some handlers read the query or body before the token, so send
            // neither a valid one nor expect more than a refusal.
            let request = Request::builder()
                .method(method.to_uppercase().as_str())
                .uri(&path)
                .header(header::CONTENT_TYPE, "application/json")
                .header("idempotency-key", uuid::Uuid::now_v7().to_string())
                .body(Body::from("{}"))
                .unwrap();
            let response = app.clone().oneshot(request).await.unwrap();
            assert_eq!(
                response.status(),
                StatusCode::UNAUTHORIZED,
                "{method} {route}"
            );
            assert_eq!(response.headers()["cache-control"], "no-store");
            assert_eq!(response.headers()["x-content-type-options"], "nosniff");
            checked += 1;
        }
    }
    assert!(checked >= 77, "{checked}");
}
