//! The focus timer, the journal and the timeline, against a real database.

#![allow(clippy::unwrap_used)]

mod common;

use axum::http::{Method, StatusCode};
use common::{User, account, course, measured, owner, path, server};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

/// Makes the running session look as if it began earlier.
async fn age(pool: &PgPool, minutes: i32) {
    sqlx::query(
        "UPDATE focus_sessions SET started_at = started_at - make_interval(mins => $1)
         WHERE ended_at IS NULL",
    )
    .bind(minutes)
    .execute(pool)
    .await
    .unwrap();
}

async fn start(user: &User<'_>, body: Value) -> (StatusCode, Value) {
    user.post("/api/v1/focus-sessions", body).await
}

async fn act(user: &User<'_>, session: &Value, action: &str) -> Value {
    let url = format!(
        "/api/v1/focus-sessions/{}/{action}",
        session["id"].as_str().unwrap()
    );
    let body = (action == "stop").then(|| json!({ "note": null }));
    let (status, answer) = user
        .send(Method::POST, &url, Some(Uuid::now_v7()), body.as_ref())
        .await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    answer
}

async fn current_value(user: &User<'_>, journey: &Value) -> String {
    let (_, journey) = user.get(&path(journey)).await;
    journey["metric"]["current"].as_str().unwrap().into()
}

#[sqlx::test]
async fn one_timer_at_a_time_and_its_minutes_reach_the_journey(pool: PgPool) {
    let app = server(&pool);
    let user = owner(&app).await;
    let journey = user.create(measured("time", "minutes", "0", None)).await;

    let body = json!({ "journey_id": journey["id"], "mode": "stopwatch" });
    let (status, session) = start(&user, body.clone()).await;
    assert_eq!(status, StatusCode::CREATED, "{session}");
    assert_eq!(session["state"], "running");
    let (status, problem) = start(&user, body).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(problem["code"], "focus_running");

    age(&pool, 30).await;
    assert_eq!(act(&user, &session, "pause").await["state"], "paused");
    let paused = act(&user, &session, "resume").await;
    assert_eq!(paused["state"], "running");
    let elapsed = paused["elapsed_s"].as_i64().unwrap();
    assert!((1800..1805).contains(&elapsed), "{elapsed}");

    let done = act(&user, &session, "stop").await;
    assert_eq!(done["state"], "finished");
    assert_eq!(current_value(&user, &journey).await, "30");
    // Stopping again changes nothing.
    act(&user, &session, "stop").await;
    assert_eq!(current_value(&user, &journey).await, "30");

    let url = format!("/api/v1/focus-sessions/{}", session["id"].as_str().unwrap());
    let done = user.get("/api/v1/focus-sessions").await.1["items"][0].clone();
    let correction = json!({ "base_revision": done["revision"], "minutes": 10, "note": "Read" });
    let (status, corrected) = user
        .send(Method::PUT, &url, Some(Uuid::now_v7()), Some(&correction))
        .await;
    assert_eq!(status, StatusCode::OK, "{corrected}");
    assert_eq!(corrected["elapsed_s"], 600);
    assert_eq!(current_value(&user, &journey).await, "10");
    let (_, list) = user.get("/api/v1/focus-sessions").await;
    assert_eq!(list["total_s"], 600);
    // The session is listed once, not again as the entry it added.
    let (_, timeline) = user.get("/api/v1/timeline?type=progress").await;
    assert_eq!(timeline["items"], json!([]));

    let (status, _) = user
        .send(Method::DELETE, &url, Some(Uuid::now_v7()), None)
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(current_value(&user, &journey).await, "0");
}

#[sqlx::test]
async fn a_pomodoro_left_running_counts_only_its_length(pool: PgPool) {
    let app = server(&pool);
    let user = owner(&app).await;
    // Not measured in time, so the session is recorded and nothing else moves.
    let journey = user.create(course()).await;
    let (status, session) = start(
        &user,
        json!({ "journey_id": journey["id"], "mode": "pomodoro", "planned_minutes": 25 }),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{session}");

    let stranger = account(&app, "other@example.com", false).await;
    let url = format!(
        "/api/v1/focus-sessions/{}/pause",
        session["id"].as_str().unwrap()
    );
    let (status, _) = stranger
        .send(Method::POST, &url, Some(Uuid::now_v7()), None)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = start(
        &stranger,
        json!({ "journey_id": journey["id"], "mode": "stopwatch" }),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    age(&pool, 180).await;
    let done = act(&user, &session, "stop").await;
    assert_eq!(done["elapsed_s"], 25 * 60);
    assert_eq!(current_value(&user, &journey).await, "26");
    let (_, list) = user.get("/api/v1/focus-sessions").await;
    assert_eq!(list["pomodoros_today"], 1);
}

#[sqlx::test]
async fn the_journal_keeps_files_sets_the_next_step_and_can_be_searched(pool: PgPool) {
    let app = server(&pool);
    let user = owner(&app).await;
    let journey = user.create(course()).await;

    let (status, problem) = user.post("/api/v1/journal", json!({ "minutes": 5 })).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{problem}");

    let (status, entry) = user
        .post(
            "/api/v1/journal",
            json!({
                "journey_id": journey["id"],
                "learned": "Colour grading uses 100% of the curves_panel",
                "next_action": "Watch lesson 27",
                "confidence": 4,
            }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{entry}");
    let (_, shown) = user.get(&path(&journey)).await;
    assert_eq!(shown["next_action"], "Watch lesson 27");

    let id = entry["id"].as_str().unwrap();
    let files = format!("/api/v1/journal/{id}/files");
    // Larger than the usual request limit, which this one route raises.
    let big = "A".repeat(2 * 1024 * 1024);
    let (status, with_file) = user
        .post(&files, json!({ "name": "../notes.bin", "data": big }))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{with_file}");
    let file = &with_file["files"][0];
    assert_eq!(file["name"], "notes.bin");
    assert_eq!(file["mime"], "application/octet-stream");
    let download = format!("/api/v1/attachments/{}", file["id"].as_str().unwrap());
    let (status, content) = user.get(&download).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(content["data"].as_str().unwrap().len(), big.len());

    let stranger = account(&app, "other@example.com", false).await;
    assert_eq!(stranger.get(&download).await.0, StatusCode::NOT_FOUND);
    let (status, _) = stranger
        .post(&files, json!({ "name": "x", "data": "eA==" }))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(stranger.get("/api/v1/journal").await.1["items"], json!([]));
    assert_eq!(stranger.get("/api/v1/timeline").await.1["items"], json!([]));

    let search = |q: &str| format!("/api/v1/timeline?q={q}");
    let (_, found) = user.get(&search("GRADING+video")).await;
    assert_eq!(found["items"][0]["kind"], "journal", "{found}");
    // `%` and `_` are ordinary letters.
    let (_, found) = user.get(&search("100%25+curves_panel")).await;
    assert_eq!(found["items"].as_array().unwrap().len(), 1);
    let (_, found) = user.get(&search("c_rves")).await;
    assert_eq!(found["items"], json!([]));
    let (_, all) = user.get("/api/v1/timeline?limit=1").await;
    assert_eq!(all["more"], true);

    let url = format!("/api/v1/journal/{id}");
    let (status, _) = user
        .send(Method::DELETE, &url, Some(Uuid::now_v7()), None)
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(user.get(&download).await.0, StatusCode::NOT_FOUND);
    assert_eq!(user.get("/api/v1/journal").await.1["items"], json!([]));
}
