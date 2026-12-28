//! Points, achievements and rewards, against a real database.

#![allow(clippy::unwrap_used)]

mod common;

use axum::http::{Method, StatusCode};
use common::{User, account, course, measured, owner, path, server};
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
async fn finishing_a_journey_is_worth_its_size_and_rewards_are_bought(pool: PgPool) {
    let app = server(&pool);
    let user = owner(&app).await;
    let mut body = measured("count", "videos", "0", Some("10"));
    body["details"]["size"] = json!("course");
    let journey = user.create(body).await;
    assert_eq!(journey["size"], "course");

    let reward = json!({ "title": "New headphones", "cost": 400 });
    let (status, reward) = write(&user, Method::POST, "/api/v1/rewards", Some(reward)).await;
    assert_eq!(status, StatusCode::CREATED, "{reward}");
    let claim = format!("/api/v1/rewards/{}/claim", reward["id"].as_str().unwrap());
    let (status, problem) = write(&user, Method::POST, &claim, None).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(problem["code"], "not_enough_xp");

    let change = json!({ "to": "completed", "base_revision": journey["revision"] });
    let (status, body) = write(
        &user,
        Method::POST,
        &format!("{}/transitions", path(&journey)),
        Some(change),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let done = progression(&user).await;
    assert_eq!(done["xp"], 500, "{done}");
    assert_eq!(done["level"], 3);

    let (status, claimed) = write(&user, Method::POST, &claim, None).await;
    assert_eq!(status, StatusCode::OK, "{claimed}");
    // Claiming twice does not spend twice.
    write(&user, Method::POST, &claim, None).await;
    let after = progression(&user).await;
    assert_eq!(after["balance"], 100);
    assert_eq!(after["xp"], 500);

    // Nobody else sees any of it.
    let other = account(&app, "other@example.com", false).await;
    let theirs = progression(&other).await;
    assert_eq!(theirs["xp"], 0);
    assert!(theirs["rewards"].as_array().unwrap().is_empty());
    let (status, _) = write(&other, Method::POST, &claim, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
