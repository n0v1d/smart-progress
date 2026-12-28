//! What the database tests share.

#![allow(clippy::unwrap_used, dead_code)]

use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use http_body_util::BodyExt;
use momentum_server::{AppState, app, config::AuthConfig};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

const SETUP_CODE: &str = "test-setup-code-123456";

pub fn server(pool: &PgPool) -> Router {
    let uploads = std::env::temp_dir().join(format!("momentum-test-{}", Uuid::now_v7()));
    app(AppState::new(
        pool.clone(),
        AuthConfig {
            bootstrap_token: Some(SETUP_CODE.into()),
            registration_enabled: true,
            trusted_proxies: Vec::new(),
        },
    )
    .with_uploads(uploads))
}

pub struct User<'a> {
    pub app: &'a Router,
    token: String,
}

impl User<'_> {
    pub async fn send(
        &self,
        method: Method,
        path: &str,
        key: Option<Uuid>,
        body: Option<&Value>,
    ) -> (StatusCode, Value) {
        let mut request = Request::builder()
            .method(method)
            .uri(path)
            .header(header::AUTHORIZATION, format!("Bearer {}", self.token));
        if let Some(key) = key {
            request = request.header("idempotency-key", key.to_string());
        }
        let body = match body {
            Some(body) => {
                request = request.header(header::CONTENT_TYPE, "application/json");
                Body::from(body.to_string())
            }
            None => Body::empty(),
        };
        let response = self
            .app
            .clone()
            .oneshot(request.body(body).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    /// An answer that is not JSON: its status, type and bytes.
    pub async fn bytes(&self, path: &str) -> (StatusCode, String, Vec<u8>) {
        let request = Request::get(path)
            .header(header::AUTHORIZATION, format!("Bearer {}", self.token))
            .body(Body::empty())
            .unwrap();
        let response = self.app.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let content_type = response.headers()[header::CONTENT_TYPE]
            .to_str()
            .unwrap()
            .to_owned();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (status, content_type, bytes.to_vec())
    }

    pub async fn get(&self, path: &str) -> (StatusCode, Value) {
        self.send(Method::GET, path, None, None).await
    }

    /// A write with a fresh operation key.
    pub async fn post(&self, path: &str, body: Value) -> (StatusCode, Value) {
        self.send(Method::POST, path, Some(Uuid::now_v7()), Some(&body))
            .await
    }

    pub async fn create(&self, body: Value) -> Value {
        let (status, journey) = self.post("/api/v1/journeys", body).await;
        assert_eq!(status, StatusCode::CREATED, "{journey}");
        journey
    }

    pub async fn log(&self, journey: &Value, kind: &str, amount: &str) -> (StatusCode, Value) {
        let body = entry(journey, kind, amount);
        self.post("/api/v1/progress-events", body).await
    }
}

pub async fn account<'a>(app: &'a Router, email: &str, first: bool) -> User<'a> {
    let mut body = json!({
        "email": email,
        "password": "a long test password",
        "display_name": "Test",
        "device": { "name": "Laptop", "platform": "macos", "app_version": "0.1.0" },
    });
    let path = if first {
        body["setup_code"] = SETUP_CODE.into();
        "/api/v1/auth/bootstrap"
    } else {
        "/api/v1/auth/register"
    };
    let response = app
        .clone()
        .oneshot(
            Request::post(path)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let answer: Value = serde_json::from_slice(&bytes).unwrap();
    User {
        app,
        token: answer["access_token"].as_str().unwrap().to_owned(),
    }
}

pub async fn owner(app: &Router) -> User<'_> {
    account(app, "owner@example.com", true).await
}

pub fn course() -> Value {
    json!({
        "method": "count",
        "status": "active",
        "details": {
            "name": "Video editing course",
            "icon": "video",
            "accent": "indigo",
            "priority": "normal",
            "category": "Learning",
            "links": [{ "title": "", "url": "https://example.com/course" }],
            "unit_label": "videos",
            "start_value": "26",
            "target_value": "100",
            "schedule": {
                "mode": "weekdays", "weekdays": 127,
                "full_target": "3", "min_target": "1"
            }
        }
    })
}

pub fn measured(method: &str, unit: &str, start: &str, target: Option<&str>) -> Value {
    json!({
        "method": method,
        "status": "active",
        "details": {
            "name": method, "icon": "target", "accent": "teal", "priority": "normal",
            "unit_label": unit, "start_value": start, "target_value": target
        }
    })
}

pub fn entry(journey: &Value, kind: &str, amount: &str) -> Value {
    json!({
        "id": Uuid::now_v7(),
        "metric_id": journey["metric"]["id"],
        "kind": kind,
        "amount": amount,
        "base_revision": journey["metric"]["revision"],
    })
}

pub fn path(journey: &Value) -> String {
    format!("/api/v1/journeys/{}", journey["id"].as_str().unwrap())
}
