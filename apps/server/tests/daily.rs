//! Today, streaks, days off, the heatmap and the dashboard, against a real
//! database. See `api.rs` for setup.

#![allow(clippy::unwrap_used)]

mod common;

use axum::http::{Method, StatusCode};
use chrono::{Datelike, Days, NaiveDate};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

fn id(value: &Value) -> Uuid {
    value["id"].as_str().unwrap().parse().unwrap()
}

/// A journey with a daily plan, on every day unless `weekdays` says otherwise.
fn planned(name: &str, full: &str, min: &str, weekdays: u8) -> Value {
    let mut body = course();
    body["details"]["name"] = name.into();
    body["details"]["schedule"] = json!({
        "mode": "weekdays", "weekdays": weekdays, "full_target": full, "min_target": min
    });
    body
}

async fn date(user: &User<'_>) -> NaiveDate {
    let (status, today) = user.get("/api/v1/today").await;
    assert_eq!(status, StatusCode::OK, "{today}");
    today["date"].as_str().unwrap().parse().unwrap()
}

/// As if the journey had been added that long ago.
async fn backdate(pool: &PgPool, journey: &Value, days: i32) {
    for sql in [
        "UPDATE journeys SET start_date = start_date - $2::int WHERE id = $1",
        "UPDATE schedule_versions SET effective_from = effective_from - $2::int WHERE journey_id = $1",
    ] {
        sqlx::query(sql)
            .bind(id(journey))
            .bind(days)
            .execute(pool)
            .await
            .unwrap();
    }
}

async fn log_on(user: &User<'_>, journey: &Value, day: NaiveDate, amount: &str) {
    let mut body = entry(journey, "add", amount);
    body["on"] = day.to_string().into();
    let (status, answer) = user.post("/api/v1/progress-events", body).await;
    assert_eq!(status, StatusCode::CREATED, "{answer}");
    assert_eq!(answer["event"]["local_date"], day.to_string());
}

async fn show(user: &User<'_>, journey: &Value) -> Value {
    user.get(&path(journey)).await.1
}

#[sqlx::test]
async fn today_groups_the_plan_and_says_where_to_start(pool: PgPool) {
    let app = server(&pool);
    let user = owner(&app).await;
    let plain = user.create(planned("Videos", "3", "1", 127)).await;
    let mut body = planned("Urgent", "2", "1", 127);
    body["details"]["priority"] = "high".into();
    let urgent = user.create(body).await;
    user.create(measured("custom", "km", "0", None)).await;

    let (_, today) = user.get("/api/v1/today").await;
    assert_eq!(today["planned"], 2);
    assert_eq!(today["completion_full"], 0);
    assert_eq!(today["start_here"], urgent["id"]);
    let groups = |today: &Value| -> Vec<(String, String)> {
        today["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| {
                (
                    i["journey"]["name"].as_str().unwrap().to_owned(),
                    i["group"].as_str().unwrap().to_owned(),
                )
            })
            .collect()
    };
    let pair = |a: &str, b: &str| (a.to_owned(), b.to_owned());
    assert_eq!(
        groups(&today),
        [
            pair("Urgent", "priority"),
            pair("Videos", "scheduled"),
            pair("custom", "optional"),
        ]
    );

    // The minimum keeps the streak; the full target finishes the day.
    user.log(&urgent, "add", "1").await;
    let (_, today) = user.get("/api/v1/today").await;
    assert_eq!(today["met_min"], 1);
    assert_eq!(today["completion_min"], 50);
    assert_eq!(today["completion_full"], 25);
    assert_eq!(today["global_streak"]["current"], 1);
    assert_eq!(today["start_here"], plain["id"]);
    let journey = show(&user, &urgent).await;
    assert_eq!(journey["today"]["status"], "met_min");
    assert_eq!(journey["today"]["left_full"], "1");
    assert_eq!(
        journey["streak"],
        json!({ "current": 1, "best": 1, "unit": "days" })
    );

    user.log(&journey, "add", "1").await;
    let (_, today) = user.get("/api/v1/today").await;
    assert_eq!(today["met_full"], 1);
    assert_eq!(groups(&today)[0], pair("Urgent", "done"));
}

#[sqlx::test]
async fn late_entries_build_a_streak_and_freezes_forgive_a_miss(pool: PgPool) {
    let app = server(&pool);
    let user = owner(&app).await;
    let journey = user.create(planned("Videos", "1", "1", 127)).await;
    let today = date(&user).await;
    backdate(&pool, &journey, 4).await;

    // Three days ago and yesterday; the day between was missed.
    log_on(&user, &journey, today - Days::new(3), "1").await;
    log_on(&user, &journey, today - Days::new(1), "1").await;
    let now = show(&user, &journey).await;
    assert_eq!(now["streak"]["current"], 2, "{now}");
    assert_eq!(now["today"]["status"], "pending");
    assert_eq!(now["today"]["credit"], "0");

    let (status, _) = user
        .send(
            Method::PATCH,
            "/api/v1/me",
            None,
            Some(&json!({ "freezes_per_month": 0 })),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(show(&user, &journey).await["streak"]["current"], 1);

    let mut body = entry(&journey, "add", "1");
    body["on"] = (today + Days::new(1)).to_string().into();
    let (status, answer) = user.post("/api/v1/progress-events", body).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{answer}");
}

#[sqlx::test]
async fn days_off_can_be_set_and_removed(pool: PgPool) {
    let app = server(&pool);
    let user = owner(&app).await;
    user.create(planned("Videos", "3", "1", 127)).await;
    let today = date(&user).await;
    let range = |from: NaiveDate, to: NaiveDate| json!({ "from": from.to_string(), "to": to.to_string(), "kind": "vacation" });

    let (status, answer) = user
        .post("/api/v1/day-exceptions", range(today, today + Days::new(2)))
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{answer}");
    let (_, view) = user.get("/api/v1/today").await;
    assert_eq!(view["day_off"], "vacation");
    assert_eq!(view["planned"], 0);
    assert_eq!(view["upcoming"].as_array().unwrap().len(), 1);
    assert_eq!(
        view["upcoming"][0]["to"],
        (today + Days::new(2)).to_string()
    );

    // The same key cannot remove a different range.
    let key = Uuid::now_v7();
    let remove = |day: NaiveDate| format!("/api/v1/day-exceptions?from={day}&to={day}");
    let (status, _) = user
        .send(Method::DELETE, &remove(today), Some(key), None)
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, answer) = user
        .send(
            Method::DELETE,
            &remove(today + Days::new(1)),
            Some(key),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{answer}");
    let (_, view) = user.get("/api/v1/today").await;
    assert_eq!(view["planned"], 1);

    // Changing the past has to be said out loud.
    let past = today - Days::new(1);
    let (status, _) = user.post("/api/v1/day-exceptions", range(past, past)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let mut body = range(past, past);
    body["edit_history"] = true.into();
    let (status, _) = user.post("/api/v1/day-exceptions", body).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
}

#[sqlx::test]
async fn a_session_can_be_moved_and_moved_back(pool: PgPool) {
    let app = server(&pool);
    let user = owner(&app).await;
    let today = date(&user).await;
    let only_today = 1 << today.weekday().num_days_from_monday();
    let journey = user.create(planned("Videos", "3", "1", only_today)).await;
    let tomorrow = today + Days::new(1);
    let move_it = |from: NaiveDate, to: NaiveDate| {
        let url = format!("{}/reschedule", path(&journey));
        let body = json!({ "from": from.to_string(), "to": to.to_string() });
        let user = &user;
        async move { user.post(&url, body).await }
    };

    let (status, answer) = move_it(today, tomorrow).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{answer}");
    assert_eq!(show(&user, &journey).await["today"]["status"], "rest");
    let (_, view) = user.get("/api/v1/today").await;
    assert_eq!(view["upcoming"].as_array().unwrap().len(), 1, "{view}");
    assert_eq!(view["upcoming"][0]["kind"], "extra");
    assert_eq!(view["upcoming"][0]["moved_from"], today.to_string());

    // Moving it again keeps where it came from; back there undoes it all.
    let later = today + Days::new(2);
    assert_eq!(move_it(tomorrow, later).await.0, StatusCode::NO_CONTENT);
    let (_, view) = user.get("/api/v1/today").await;
    assert_eq!(view["upcoming"][0]["moved_from"], today.to_string());
    assert_eq!(move_it(later, today).await.0, StatusCode::NO_CONTENT);
    let (_, view) = user.get("/api/v1/today").await;
    assert_eq!(view["upcoming"], json!([]));
    assert_eq!(view["planned"], 1);

    let (status, _) = move_it(tomorrow, later).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "nothing that day");
}

#[sqlx::test]
async fn heatmap_day_and_dashboard_show_the_same_work(pool: PgPool) {
    let app = server(&pool);
    let user = owner(&app).await;
    let today = date(&user).await;
    let mut body = planned("Videos", "2", "1", 127);
    body["details"]["deadline"] = (today + Days::new(10)).to_string().into();
    let videos = user.create(body).await;
    let time = user.create(measured("time", "minutes", "0", None)).await;
    user.log(&videos, "add", "3").await;
    user.log(&time, "add", "45").await;

    let (status, map) = user.get("/api/v1/heatmap").await;
    assert_eq!(status, StatusCode::OK, "{map}");
    assert_eq!(
        map["days"],
        json!([{ "date": today.to_string(), "level": 4, "mark": null }])
    );
    let (_, one) = user
        .get(&format!("/api/v1/heatmap?journey_id={}", id(&videos)))
        .await;
    assert_eq!(one["days"][0]["level"], 4);
    let (_, none) = user.get("/api/v1/heatmap?category=nothing").await;
    assert_eq!(none["days"], json!([]));

    let (_, day) = user.get(&format!("/api/v1/days/{today}")).await;
    assert_eq!(day["minutes"], "45");
    assert_eq!(day["journeys"][0]["status"], "met_full");
    assert_eq!(day["journeys"][0]["entries"][0]["amount"], "3");
    assert_eq!(day["journeys"][1]["entries"][0]["method"], "time");

    let (status, dash) = user.get("/api/v1/dashboard").await;
    assert_eq!(status, StatusCode::OK, "{dash}");
    assert_eq!(dash["global_streak"]["current"], 1);
    assert_eq!(dash["perfect_streak"]["current"], 1);
    assert_eq!(dash["week"]["entries"], 2);
    assert_eq!(dash["week"]["minutes"], "45");
    assert_eq!(dash["deadlines"][0]["days_left"], 10);
    assert_eq!(dash["continue_journey"]["id"], time["id"]);
    assert_eq!(dash["completed"], json!([]));

    // A finished journey keeps the day it was won.
    let current = show(&user, &videos).await;
    let body = json!({ "to": "completed", "base_revision": current["revision"] });
    user.post(&format!("{}/transitions", path(&videos)), body)
        .await;
    let (_, dash) = user.get("/api/v1/dashboard").await;
    assert_eq!(dash["completed"][0]["id"], videos["id"]);
    assert_eq!(dash["global_streak"]["current"], 1);
    assert_eq!(dash["deadlines"], json!([]));
}

#[sqlx::test]
async fn other_people_see_none_of_it(pool: PgPool) {
    let app = server(&pool);
    let user = owner(&app).await;
    let journey = user.create(planned("Videos", "3", "1", 127)).await;
    user.log(&journey, "add", "3").await;
    let today = date(&user).await;
    let other = account(&app, "other@example.com", false).await;

    let (_, view) = other.get("/api/v1/today").await;
    assert_eq!(view["items"], json!([]));
    assert_eq!(view["global_streak"]["current"], 0);
    let (_, map) = other.get("/api/v1/heatmap").await;
    assert_eq!(map["days"], json!([]));
    let (status, _) = other
        .get(&format!("/api/v1/heatmap?journey_id={}", id(&journey)))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (_, day) = other.get(&format!("/api/v1/days/{today}")).await;
    assert_eq!(day["journeys"], json!([]));

    let rest = json!({
        "from": today.to_string(), "to": today.to_string(),
        "kind": "rest", "journey_id": journey["id"]
    });
    let (status, _) = other.post("/api/v1/day-exceptions", rest).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let moved = json!({ "from": today.to_string(), "to": (today + Days::new(1)).to_string() });
    let (status, _) = other
        .post(&format!("{}/reschedule", path(&journey)), moved)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
