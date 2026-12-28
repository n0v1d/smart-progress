//! Points, achievements and the shop, against a real database.

#![allow(clippy::unwrap_used)]

mod common;

use axum::http::{Method, StatusCode};
use common::{User, account, course, owner, path, server};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

async fn progression(user: &User<'_>) -> Value {
    let (status, body) = user.get("/api/v1/progression").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body
}

async fn write(
    user: &User<'_>,
    method: Method,
    url: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    user.send(method, url, Some(Uuid::now_v7()), body.as_ref())
        .await
}

#[sqlx::test]
async fn points_are_counted_once_and_taken_back_when_undone(pool: PgPool) {
    let app = server(&pool);
    let user = owner(&app).await;
    let journey = user.create(course()).await;
    assert_eq!(progression(&user).await["xp"], 0);

    let target = journey["schedule"]["full_target"]
        .as_str()
        .unwrap()
        .to_owned();
    let (status, logged) = user.log(&journey, "add", &target).await;
    assert_eq!(status, StatusCode::CREATED, "{logged}");
    let first = progression(&user).await;
    assert_eq!(first["xp"], 25, "{first}");
    assert_eq!(first["today_xp"], 25);
    // Reading again adds nothing.
    assert_eq!(progression(&user).await["xp"], 25);
    let first_step = first["achievements"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["code"] == "first_day")
        .unwrap();
    assert!(first_step["unlocked_at"].is_string());
    assert!(!first["news"].as_array().unwrap().is_empty());

    let (status, _) = write(&user, Method::POST, "/api/v1/progression/seen", None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert!(
        progression(&user).await["news"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    // Undo the entry: the ledger gets reversing rows, and the total returns.
    let history = user.get(&format!("{}/history", path(&journey))).await.1;
    let event = history["items"][0]["id"].as_str().unwrap().to_owned();
    let (status, body) = write(
        &user,
        Method::POST,
        &format!("/api/v1/progress-events/{event}/void"),
        None,
    )
    .await;
    assert!(status.is_success(), "{status} {body}");
    let after = progression(&user).await;
    assert_eq!(after["xp"], 0, "{after}");
    assert!(
        after["history"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["title"].as_str().unwrap().starts_with("Taken back"))
    );
}

#[sqlx::test]
async fn a_day_has_a_limit_and_the_shop_needs_points(pool: PgPool) {
    let app = server(&pool);
    let user = owner(&app).await;
    let buy = || {
        write(
            &user,
            Method::POST,
            "/api/v1/purchases",
            Some(json!({ "item": "streak_freeze" })),
        )
    };

    // Three journeys finished on one date are still one day's worth.
    for _ in 0..3 {
        let journey = user.create(course()).await;
        user.log(&journey, "add", "74").await;
    }
    let after = progression(&user).await;
    assert_eq!(after["xp"], 100, "{after}");
    let (status, answer) = buy().await;
    assert_eq!(status, StatusCode::CONFLICT, "{answer}");
    assert_eq!(answer["code"], "not_enough_xp");

    // One of them finished the day before adds that day's worth.
    sqlx::query(
        "UPDATE journeys SET completed_at = completed_at - interval '1 day'
         WHERE id = (SELECT id FROM journeys LIMIT 1)",
    )
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(progression(&user).await["xp"], 200);
    let (status, answer) = buy().await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{answer}");
    let after = progression(&user).await;
    assert_eq!(after["balance"], 0, "{after}");
    assert_eq!(after["xp"], 200);
    assert_eq!(after["shop"][0]["held"], 1);

    // None of this is anyone else's.
    let other = account(&app, "second@example.com", false).await;
    let theirs = progression(&other).await;
    assert_eq!(theirs["xp"], 0);
    assert_eq!(theirs["shop"][0]["held"], 0);
}
