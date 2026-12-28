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
        json!({ "current": 1, "best": 1, "unit": "days", "freezes": 0, "toward_freeze": 1 })
    );

    user.log(&journey, "add", "1").await;
    let (_, today) = user.get("/api/v1/today").await;
    assert_eq!(today["met_full"], 1);
    assert_eq!(groups(&today)[0], pair("Urgent", "done"));
}

/// As a device that was offline then would send it.
async fn done_earlier(user: &User<'_>, journey: &Value, day: NaiveDate) {
    let mut body = entry(journey, "add", "1");
    body["occurred_at"] = format!("{day}T06:30:00Z").into();
    let (status, answer) = user.post("/api/v1/progress-events", body).await;
    assert_eq!(status, StatusCode::CREATED, "{answer}");
}

#[sqlx::test]
async fn three_days_in_a_row_earn_a_freeze_that_forgives_a_miss(pool: PgPool) {
    let app = server(&pool);
    let user = owner(&app).await;
    let journey = user.create(planned("Videos", "1", "1", 127)).await;
    let today = date(&user).await;
    backdate(&pool, &journey, 4).await;

    for ago in [4, 3, 2] {
        done_earlier(&user, &journey, today - Days::new(ago)).await;
    }
    // Yesterday was missed.
    let now = show(&user, &journey).await;
    assert_eq!(now["streak"]["current"], 3, "{now}");
    assert_eq!(now["streak"]["freezes"], 0);
    assert_eq!(now["today"]["status"], "pending");
}

#[sqlx::test]
async fn only_today_and_yesterday_can_be_logged_by_hand(pool: PgPool) {
    let app = server(&pool);
    let user = owner(&app).await;
    let journey = user.create(planned("Videos", "1", "1", 127)).await;
    let today = date(&user).await;
    log_on(&user, &journey, today - Days::new(1), "1").await;

    for day in [today - Days::new(2), today + Days::new(1)] {
        let mut body = entry(&journey, "add", "1");
        body["on"] = day.to_string().into();
        let (status, answer) = user.post("/api/v1/progress-events", body).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{answer}");
    }
}

#[sqlx::test]
async fn days_off_are_one_short_break_a_month(pool: PgPool) {
    let app = server(&pool);
    let user = owner(&app).await;
    user.create(planned("Videos", "3", "1", 127)).await;
    let today = date(&user).await;
    let range = |from: NaiveDate, to: NaiveDate| json!({ "from": from.to_string(), "to": to.to_string(), "kind": "vacation" });
    let book = |days: u64| {
        let body = range(today, today + Days::new(days - 1));
        let user = &user;
        async move { user.post("/api/v1/day-exceptions", body).await }
    };

    let past = today - Days::new(1);
    let (status, _) = user.post("/api/v1/day-exceptions", range(past, past)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let (status, answer) = book(5).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{answer}");

    let (status, answer) = book(3).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{answer}");
    let (_, view) = user.get("/api/v1/today").await;
    assert_eq!(view["day_off"], "vacation");
    assert_eq!(view["planned"], 0);
    assert_eq!(
        view["allowance"],
        json!({ "breaks_left": 0, "most_days": 4 })
    );
    assert_eq!(
        view["upcoming"][0]["to"],
        (today + Days::new(2)).to_string()
    );

    // Removing it before any day has passed gives the break back.
    let remove = format!(
        "/api/v1/day-exceptions?from={today}&to={}",
        today + Days::new(2)
    );
    let (status, _) = user
        .send(Method::DELETE, &remove, Some(Uuid::now_v7()), None)
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, view) = user.get("/api/v1/today").await;
    assert_eq!(view["allowance"]["breaks_left"], 1);

    // A bought "longer break" stretches one booking to six days.
    buy(&pool, "longer_break").await;
    let (_, view) = user.get("/api/v1/today").await;
    assert_eq!(view["allowance"]["most_days"], 6);
    assert_eq!(book(6).await.0, StatusCode::NO_CONTENT);
    let (_, view) = user.get("/api/v1/today").await;
    assert_eq!(
        view["allowance"],
        json!({ "breaks_left": 0, "most_days": 4 })
    );
}

/// As if bought in the shop, without earning the points first.
async fn buy(pool: &PgPool, item: &str) {
    sqlx::query(
        "INSERT INTO purchases (user_id, item, cost, local_date, change_seq)
         SELECT id, $1, 1, current_date, 0 FROM users",
    )
    .bind(item)
    .execute(pool)
    .await
    .unwrap();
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

    // A session moves once; back where it came from undoes that.
    let later = today + Days::new(2);
    let (status, answer) = move_it(tomorrow, later).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{answer}");
    assert_eq!(move_it(tomorrow, today).await.0, StatusCode::NO_CONTENT);
    let (_, view) = user.get("/api/v1/today").await;
    assert_eq!(view["upcoming"], json!([]));
    assert_eq!(view["planned"], 1);

    let (status, _) = move_it(tomorrow, later).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "nothing that day");
}

async fn change(user: &User<'_>, journey: &Value, to: &str) -> Value {
    let body = json!({ "to": to, "base_revision": show(user, journey).await["revision"] });
    let (status, answer) = user
        .post(&format!("{}/transitions", path(journey)), body)
        .await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    answer
}

#[sqlx::test]
async fn pausing_cannot_skip_today_and_a_day_away_ends_the_streak(pool: PgPool) {
    let app = server(&pool);
    let user = owner(&app).await;
    let journey = user.create(planned("Videos", "1", "1", 127)).await;
    let today = date(&user).await;
    backdate(&pool, &journey, 3).await;
    for ago in [3, 2] {
        done_earlier(&user, &journey, today - Days::new(ago)).await;
    }

    // Today is still asked for, and the pause starts tomorrow.
    let paused = change(&user, &journey, "paused").await;
    assert_eq!(paused["today"]["status"], "pending", "{paused}");
    let from: NaiveDate = sqlx::query_scalar("SELECT from_date FROM journey_pauses")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(from, today + Days::new(1));
    // Taken back at once, nothing is left of it.
    change(&user, &journey, "active").await;
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM journey_pauses")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(left, 0);

    // As if paused yesterday morning and resumed now.
    change(&user, &journey, "paused").await;
    sqlx::query("UPDATE journey_pauses SET from_date = $1")
        .bind(today - Days::new(1))
        .execute(&pool)
        .await
        .unwrap();
    let resumed = change(&user, &journey, "active").await;
    assert_eq!(resumed["streak"]["current"], 0, "{resumed}");
    assert_eq!(resumed["streak"]["best"], 2);
}

#[sqlx::test]
async fn a_plan_change_waits_for_today_to_be_done(pool: PgPool) {
    let app = server(&pool);
    let user = owner(&app).await;
    let journey = user.create(planned("Videos", "3", "3", 127)).await;
    let today = date(&user).await;
    backdate(&pool, &journey, 2).await;
    let edit = |full: &str| {
        let body = planned("Videos", full, full, 127);
        let user = &user;
        let journey = &journey;
        async move {
            let revision = show(user, journey).await["revision"].clone();
            let body = json!({ "base_revision": revision, "details": body["details"] });
            let (status, answer) = user
                .send(
                    Method::PUT,
                    &path(journey),
                    Some(Uuid::now_v7()),
                    Some(&body),
                )
                .await;
            assert_eq!(status, StatusCode::OK, "{answer}");
            answer
        }
    };

    let easier = edit("1").await;
    assert_eq!(easier["today"]["full_target"], "3", "{easier}");
    assert_eq!(easier["schedule"]["full_target"], "1");
    assert_eq!(easier["schedule_from"], (today + Days::new(1)).to_string());

    // Once today is done, the next change counts at once.
    user.log(&journey, "add", "3").await;
    let now = edit("2").await;
    assert_eq!(now["schedule_from"], Value::Null, "{now}");
    assert_eq!(now["today"]["full_target"], "2");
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
