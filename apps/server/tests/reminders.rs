//! Reminders, the inbox, reports and predictions, against a real database.

#![allow(clippy::unwrap_used)]

mod common;

use axum::http::{Method, StatusCode};
use common::{User, account, course, owner, path, server};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

/// Only what does not depend on the time of day the test runs at.
fn only_encouragement() -> Value {
    json!({
        "enabled": true, "morning": null, "evening": null, "streak": null,
        "inactivity_days": 0, "deadlines": true, "encouragement": false,
        "weekly_review": false, "monthly_review": false,
        "quiet_from": null, "quiet_to": null, "daily_limit": 5
    })
}

async fn put(user: &User<'_>, url: &str, body: &Value) -> (StatusCode, Value) {
    user.send(Method::PUT, url, None, Some(body)).await
}

async fn post(user: &User<'_>, url: &str, body: Option<Value>) -> (StatusCode, Value) {
    user.send(Method::POST, url, Some(Uuid::now_v7()), body.as_ref())
        .await
}

/// A journey due today, so there is something to remind about at any hour after
/// midnight.
async fn due_today(user: &User<'_>) -> Value {
    let today = user.get("/api/v1/today").await.1["date"].clone();
    let mut body = course();
    body["details"]["deadline"] = today;
    user.create(body).await
}

#[sqlx::test]
async fn a_reminder_is_raised_once_and_shown_on_one_device(pool: PgPool) {
    let app = server(&pool);
    let laptop = owner(&app).await;
    let (status, _) = put(&laptop, "/api/v1/reminders", &only_encouragement()).await;
    assert_eq!(status, StatusCode::OK);
    let journey = due_today(&laptop).await;
    // The same person signing in again is a second device.
    let (status, login) = laptop
        .send(
            Method::POST,
            "/api/v1/auth/login",
            None,
            Some(&json!({
                "email": "owner@example.com",
                "password": "a long test password",
                "device": { "name": "Desktop", "platform": "windows", "app_version": "0.1.0" }
            })),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{login}");

    let (status, first) = post(&laptop, "/api/v1/notifications/deliver", None).await;
    assert_eq!(status, StatusCode::OK, "{first}");
    assert_eq!(first["items"].as_array().unwrap().len(), 1, "{first}");
    assert_eq!(first["items"][0]["kind"], "deadline");
    // The other device asks while the first still holds it, and gets nothing.
    let token = login["access_token"].as_str().unwrap();
    let claim = axum::http::Request::post("/api/v1/notifications/deliver")
        .header("authorization", format!("Bearer {token}"))
        .body(axum::body::Body::empty())
        .unwrap();
    let response = tower::ServiceExt::oneshot(app.clone(), claim)
        .await
        .unwrap();
    let bytes = axum::body::to_bytes(response.into_body(), 100_000)
        .await
        .unwrap();
    let second: Value = serde_json::from_slice(&bytes).unwrap();
    assert!(second["items"].as_array().unwrap().is_empty(), "{second}");
    let ids = json!({ "ids": [first["items"][0]["id"]] });
    let (status, _) = post(&laptop, "/api/v1/notifications/shown", Some(ids)).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, again) = post(&laptop, "/api/v1/notifications/deliver", None).await;
    assert!(again["items"].as_array().unwrap().is_empty(), "{again}");

    let (_, inbox) = laptop.get("/api/v1/notifications").await;
    assert_eq!(inbox["items"].as_array().unwrap().len(), 1);
    assert_eq!(inbox["unread"], 1);
    let id = inbox["items"][0]["id"].as_str().unwrap().to_owned();
    let (status, _) = post(
        &laptop,
        &format!("/api/v1/notifications/{id}/snooze"),
        Some(json!({ "minutes": 60 })),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(laptop.get("/api/v1/notifications").await.1["unread"], 0);

    // Nobody else can touch it.
    let other = account(&app, "other@example.com", false).await;
    let (status, _) = post(&other, &format!("/api/v1/notifications/{id}/read"), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let reminder = json!({ "at": "18:30", "weekdays": 127 });
    let url = format!("{}/reminder", path(&journey));
    assert_eq!(put(&other, &url, &reminder).await.0, StatusCode::NOT_FOUND);
    assert_eq!(put(&laptop, &url, &reminder).await.0, StatusCode::OK);
    let (_, saved) = laptop.get("/api/v1/reminders").await;
    assert_eq!(saved["journeys"][0]["at"], "18:30");
}

#[sqlx::test]
async fn a_report_adds_up_and_predicts(pool: PgPool) {
    let app = server(&pool);
    let user = owner(&app).await;
    let journey = user.create(course()).await;
    let (status, _) = user.log(&journey, "add", "3").await;
    assert_eq!(status, StatusCode::CREATED);

    let (status, report) = user.get("/api/v1/reports?period=week").await;
    assert_eq!(status, StatusCode::OK, "{report}");
    assert_eq!(report["buckets"].as_array().unwrap().len(), 7);
    assert_eq!(report["totals"]["entries"], 1);
    assert_eq!(report["totals"]["active_days"], 1);
    assert_eq!(report["previous"]["entries"], 0);
    let (_, year) = user.get("/api/v1/reports?period=year").await;
    assert_eq!(year["buckets"].as_array().unwrap().len(), 12);
    let (status, _) = user.get("/api/v1/reports?period=fortnight").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    let (status, answer) = user.get(&format!("{}/forecast", path(&journey))).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    // One day of work is not enough to name a date.
    assert_eq!(answer["forecast"]["predicted"], Value::Null);
    assert_eq!(answer["forecast"]["remaining"], "71");
}
