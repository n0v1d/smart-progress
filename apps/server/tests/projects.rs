//! Tasks, milestones, ideas and the active limit, against a real database.

#![allow(clippy::unwrap_used)]

mod common;

use axum::http::{Method, StatusCode};
use common::{User, account, course, measured, owner, path, server};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

fn task(title: &str, needs: &[&Value]) -> Value {
    json!({ "title": title, "priority": "normal", "weight": 1,
            "needs": needs.iter().map(|t| t["id"].clone()).collect::<Vec<_>>() })
}

/// Adds a task and returns the whole answer.
async fn add(user: &User<'_>, journey: &Value, body: Value) -> Value {
    let (status, list) = user.post(&format!("{}/tasks", path(journey)), body).await;
    assert_eq!(status, StatusCode::CREATED, "{list}");
    list
}

fn named<'a>(list: &'a Value, title: &str) -> &'a Value {
    list["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["title"] == title)
        .unwrap()
}

async fn tick(user: &User<'_>, task: &Value, done: bool) -> (StatusCode, Value) {
    let url = format!("/api/v1/tasks/{}/completion", task["id"].as_str().unwrap());
    user.post(&url, json!({ "done": done })).await
}

fn task_journey() -> Value {
    let mut body = measured("tasks", "tasks", "7", None);
    body["details"]["schedule"] = json!({
        "mode": "weekdays", "weekdays": 127, "full_target": "2", "min_target": "1"
    });
    body
}

#[sqlx::test]
async fn ticking_tasks_moves_the_journey_and_counts_as_work(pool: PgPool) {
    let app = server(&pool);
    let user = owner(&app).await;
    let journey = user.create(task_journey()).await;
    // There is no "already done" number for a task list.
    assert_eq!(journey["metric"]["current"], "0");

    let list = add(&user, &journey, json!({ "task": task("Wire it", &[]) })).await;
    let wire = named(&list, "Wire it").clone();
    let list = add(
        &user,
        &journey,
        json!({ "task": task("Test it", &[&wire]) }),
    )
    .await;
    let test = named(&list, "Test it").clone();
    let list = add(
        &user,
        &journey,
        json!({ "task": task("Buy parts", &[]), "done_before": true }),
    )
    .await;
    assert_eq!(list["journey"]["metric"]["current"], "1");
    assert_eq!(list["journey"]["metric"]["target_value"], "3");
    assert_eq!(
        list["journey"]["today"]["credit"], "0",
        "done earlier is not work"
    );
    assert_eq!(list["journey"]["next_task"]["title"], "Wire it");

    let (status, problem) = tick(&user, &test, true).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(problem["code"], "task_blocked");

    let (status, list) = tick(&user, &wire, true).await;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert_eq!(list["journey"]["today"]["status"], "met_min");
    assert_eq!(list["journey"]["streak"]["current"], 1);
    assert_eq!(list["journey"]["next_task"]["title"], "Test it");

    // The day view names what was ticked.
    let date = list["journey"]["today"]["date"]
        .as_str()
        .unwrap()
        .to_owned();
    let (_, day) = user.get(&format!("/api/v1/days/{date}")).await;
    assert_eq!(day["journeys"][0]["tasks"], json!(["Wire it"]));

    let (_, list) = tick(&user, &wire, false).await;
    assert_eq!(list["journey"]["today"]["credit"], "0");
    assert_eq!(list["journey"]["metric"]["current"], "1");
}

#[sqlx::test]
async fn subtasks_make_up_their_parent_and_waiting_in_a_circle_is_refused(pool: PgPool) {
    let app = server(&pool);
    let user = owner(&app).await;
    let journey = user.create(task_journey()).await;
    let list = add(&user, &journey, json!({ "task": task("Enclosure", &[]) })).await;
    let parent = named(&list, "Enclosure").clone();
    let list = add(
        &user,
        &journey,
        json!({ "parent_id": parent["id"], "task": task("Print", &[]) }),
    )
    .await;
    let child = named(&list, "Print").clone();
    assert_eq!(
        list["journey"]["metric"]["target_value"], "1",
        "only leaves count"
    );

    let (status, _) = tick(&user, &parent, true).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let (_, list) = tick(&user, &child, true).await;
    assert_eq!(named(&list, "Enclosure")["done"], true);

    // A parent cannot wait for its own subtask's parent.
    let body = json!({ "base_revision": named(&list, "Print")["revision"],
                       "task": task("Print", &[&parent]) });
    let url = format!("/api/v1/tasks/{}", child["id"].as_str().unwrap());
    let (status, problem) = user
        .send(Method::PUT, &url, Some(Uuid::now_v7()), Some(&body))
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{problem}");

    let url = format!("/api/v1/tasks/{}", parent["id"].as_str().unwrap());
    let (status, list) = user
        .send(Method::DELETE, &url, Some(Uuid::now_v7()), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(list["items"], json!([]), "subtasks go with their parent");

    let stranger = account(&app, "other@example.com", false).await;
    let (status, _) = stranger.get(&format!("{}/tasks", path(&journey))).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn weighted_milestones_read_56_25(pool: PgPool) {
    let app = server(&pool);
    let user = owner(&app).await;
    let journey = user.create(measured("milestones", "%", "0", None)).await;
    let mut list = Value::Null;
    for (title, weight, percent) in [
        ("Research", 10, 100),
        ("Hardware", 35, 75),
        ("Software", 40, 50),
        ("Enclosure", 15, 0),
    ] {
        let (status, answer) = user
            .post(
                &format!("{}/milestones", path(&journey)),
                json!({ "title": title, "weight": weight, "percent": percent }),
            )
            .await;
        assert_eq!(status, StatusCode::CREATED, "{answer}");
        list = answer;
    }
    assert_eq!(list["overall"], "56.25");
    assert_eq!(list["journey"]["metric"]["current"], "56.25");
    assert_eq!(list["journey"]["metric"]["percent"], 56);
    assert!(list["items"][0]["completed_on"].is_string());
    let (_, heat) = user.get("/api/v1/heatmap").await;
    assert_eq!(heat["days"][0]["mark"], "milestone");

    // They record where the project stands, so there is no daily plan.
    let mut planned = measured("milestones", "%", "0", None);
    planned["details"]["schedule"] =
        json!({ "mode": "weekdays", "weekdays": 127, "full_target": "1", "min_target": "1" });
    let (status, _) = user.post("/api/v1/journeys", planned).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let (status, _) = user.log(&list["journey"], "set", "90").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[sqlx::test]
async fn an_idea_keeps_its_notes_and_starts_as_a_journey(pool: PgPool) {
    let app = server(&pool);
    let user = owner(&app).await;
    let idea = json!({
        "name": "Smart mirror", "priority": "low", "icon": "cpu", "accent": "violet",
        "difficulty": "hard", "estimated_cost": "4500", "currency": "inr",
        "skills": ["soldering", " "], "notes": "Use an old monitor"
    });
    let (status, saved) = user.post("/api/v1/ideas", idea).await;
    assert_eq!(status, StatusCode::CREATED, "{saved}");
    assert_eq!(saved["currency"], "INR");
    assert_eq!(saved["skills"], json!(["soldering"]));

    let (_, today) = user.get("/api/v1/today").await;
    assert_eq!(today["items"], json!([]), "an idea asks nothing of today");

    let mut start = course();
    let body = json!({
        "base_revision": saved["revision"], "method": "count", "status": "active",
        "details": start["details"].take()
    });
    let url = format!("/api/v1/ideas/{}/start", saved["id"].as_str().unwrap());
    let (status, journey) = user.post(&url, body).await;
    assert_eq!(status, StatusCode::OK, "{journey}");
    assert_eq!(journey["status"], "active");
    assert_eq!(journey["metric"]["method"], "count");
    assert_eq!(journey["metric"]["current"], "26");
    assert_eq!(journey["today"]["scheduled"], true);

    let (_, ideas) = user.get("/api/v1/ideas").await;
    assert_eq!(ideas["items"], json!([]));
    assert_eq!(ideas["active"], 1);
}

#[sqlx::test]
async fn no_more_journeys_start_than_the_limit_allows(pool: PgPool) {
    let app = server(&pool);
    let user = owner(&app).await;
    let (status, _) = user
        .send(
            Method::PATCH,
            "/api/v1/me",
            None,
            Some(&json!({ "active_limit": 1 })),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let first = user.create(course()).await;

    let (status, problem) = user.post("/api/v1/journeys", course()).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(problem["code"], "active_limit_reached");

    let mut planned = course();
    planned["status"] = "planned".into();
    let second = user.create(planned).await;
    let go = |journey: &Value, to: &str| {
        (
            format!("{}/transitions", path(journey)),
            json!({ "to": to, "base_revision": journey["revision"] }),
        )
    };
    let (url, body) = go(&second, "active");
    assert_eq!(user.post(&url, body).await.0, StatusCode::CONFLICT);

    let (url, body) = go(&first, "paused");
    assert_eq!(user.post(&url, body).await.0, StatusCode::OK);
    let (url, body) = go(&second, "active");
    assert_eq!(user.post(&url, body).await.0, StatusCode::OK);
}
