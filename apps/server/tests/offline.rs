//! What a device sends after working without a connection.

#![allow(clippy::unwrap_used)]

mod common;

use axum::http::{Method, StatusCode};
use chrono::{Duration, SecondsFormat, Utc};
use common::{measured, owner, path, server};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

fn ago(minutes: i64) -> String {
    (Utc::now() - Duration::minutes(minutes)).to_rfc3339_opts(SecondsFormat::Secs, true)
}

#[sqlx::test]
async fn work_done_offline_arrives_once_with_its_own_times(pool: PgPool) {
    let app = server(&pool);
    let user = owner(&app).await;
    let journey = user.create(measured("time", "minutes", "0", None)).await;
    let cursor = || async { user.get("/api/v1/sync/cursor").await.1["cursor"].clone() };
    let before = cursor().await;

    // A session timed entirely on the device, sent twice.
    let session = json!({
        "id": Uuid::now_v7(), "journey_id": journey["id"], "task_id": null,
        "mode": "stopwatch", "planned_minutes": null,
        "started_at": ago(60), "ended_at": ago(20), "paused_seconds": 600, "note": "On a train"
    });
    let key = Uuid::now_v7();
    for _ in 0..2 {
        let (status, saved) = user
            .send(
                Method::POST,
                "/api/v1/focus-sessions/record",
                Some(key),
                Some(&session),
            )
            .await;
        assert_eq!(status, StatusCode::CREATED, "{saved}");
        assert_eq!(saved["elapsed_s"], 1800);
        assert_eq!(saved["state"], "finished");
    }
    let (_, seen) = user.get(&path(&journey)).await;
    assert_eq!(seen["metric"]["current"], "30");
    assert_ne!(cursor().await, before);

    let written = ago(24 * 60 * 2);
    let note = json!({
        "journey_id": null, "completed": "", "learned": "", "problems": "", "solutions": "",
        "body": "Written without a connection", "next_action": "", "confidence": null,
        "minutes": null, "at": written
    });
    let (status, entry) = user.post("/api/v1/journal", note.clone()).await;
    assert_eq!(status, StatusCode::CREATED, "{entry}");
    assert_eq!(entry["occurred_at"], written);

    // Times are trusted only so far.
    let mut ahead = note;
    ahead["at"] = json!(ago(-60));
    let (status, problem) = user.post("/api/v1/journal", ahead).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{problem}");

    let base = path(&journey);
    let (_, tasks) = user
        .post(
            &format!("{base}/tasks"),
            json!({ "task": { "title": "Read", "priority": "normal", "weight": 1 } }),
        )
        .await;
    let task = tasks["items"][0]["id"].as_str().unwrap().to_owned();
    let done_at = ago(24 * 60 * 3);
    let (status, after) = user
        .post(
            &format!("/api/v1/tasks/{task}/completion"),
            json!({ "done": true, "at": done_at }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{after}");
    assert_eq!(
        after["items"][0]["done_on"],
        done_at[..10].to_owned(),
        "dated when it was done"
    );
}
