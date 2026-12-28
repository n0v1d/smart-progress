//! Journeys and progress, against a real database. See `api.rs` for setup.

#![allow(clippy::unwrap_used)]

use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use http_body_util::BodyExt;
use momentum_server::{AppState, app, config::AuthConfig};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

const SETUP_CODE: &str = "test-setup-code-123456";

fn server(pool: &PgPool) -> Router {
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

struct User<'a> {
    app: &'a Router,
    token: String,
}

impl User<'_> {
    async fn send(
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

    async fn get(&self, path: &str) -> (StatusCode, Value) {
        self.send(Method::GET, path, None, None).await
    }

    /// A write with a fresh operation key.
    async fn post(&self, path: &str, body: Value) -> (StatusCode, Value) {
        self.send(Method::POST, path, Some(Uuid::now_v7()), Some(&body))
            .await
    }

    async fn create(&self, body: Value) -> Value {
        let (status, journey) = self.post("/api/v1/journeys", body).await;
        assert_eq!(status, StatusCode::CREATED, "{journey}");
        journey
    }

    async fn log(&self, journey: &Value, kind: &str, amount: &str) -> (StatusCode, Value) {
        let body = entry(journey, kind, amount);
        self.post("/api/v1/progress-events", body).await
    }
}

async fn account<'a>(app: &'a Router, email: &str, first: bool) -> User<'a> {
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

async fn owner(app: &Router) -> User<'_> {
    account(app, "owner@example.com", true).await
}

fn course() -> Value {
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

fn measured(method: &str, unit: &str, start: &str, target: Option<&str>) -> Value {
    json!({
        "method": method,
        "status": "active",
        "details": {
            "name": method, "icon": "target", "accent": "teal", "priority": "normal",
            "unit_label": unit, "start_value": start, "target_value": target
        }
    })
}

fn entry(journey: &Value, kind: &str, amount: &str) -> Value {
    json!({
        "id": Uuid::now_v7(),
        "metric_id": journey["metric"]["id"],
        "kind": kind,
        "amount": amount,
        "base_revision": journey["metric"]["revision"],
    })
}

fn path(journey: &Value) -> String {
    format!("/api/v1/journeys/{}", journey["id"].as_str().unwrap())
}

#[sqlx::test]
async fn starting_progress_creates_no_activity(pool: PgPool) {
    let app = server(&pool);
    let user = owner(&app).await;
    let journey = user.create(course()).await;

    assert_eq!(journey["metric"]["current"], "26");
    assert_eq!(journey["metric"]["percent"], 26);
    assert_eq!(journey["metric"]["remaining"], "74");
    assert_eq!(journey["today"]["credit"], "0");
    assert_eq!(journey["today"]["full_target"], "3");
    assert_eq!(journey["today"]["min_mark"], 27.0);
    assert_eq!(journey["today"]["full_mark"], 29.0);
    assert_eq!(journey["category"], "Learning");
    assert_eq!(journey["metric"]["kinds"], json!(["add", "set", "correct"]));
    assert_eq!(
        journey["next_statuses"],
        json!(["paused", "completed", "archived", "discontinued"])
    );
    assert_eq!(journey["links"][0]["title"], "https://example.com/course");

    let (_, history) = user.get(&format!("{}/history", path(&journey))).await;
    assert_eq!(history["items"], json!([]));
}

#[sqlx::test]
async fn a_repeated_request_adds_once(pool: PgPool) {
    let app = server(&pool);
    let user = owner(&app).await;
    let journey = user.create(course()).await;
    let body = entry(&journey, "add", "1");
    let key = Uuid::now_v7();

    let send = || {
        user.send(
            Method::POST,
            "/api/v1/progress-events",
            Some(key),
            Some(&body),
        )
    };
    let (first, second) = tokio::join!(send(), send());
    let third = send().await;
    for (status, answer) in [&first, &second, &third] {
        assert_eq!(*status, StatusCode::CREATED);
        assert_eq!(answer, &first.1, "every repeat gets the first answer");
    }

    let (_, now) = user.get(&path(&journey)).await;
    assert_eq!(now["metric"]["current"], "27");
    assert_eq!(now["today"]["credit"], "1");

    // The same key for something else is a mistake, not a repeat.
    let other = entry(&journey, "add", "5");
    let (status, answer) = user
        .send(
            Method::POST,
            "/api/v1/progress-events",
            Some(key),
            Some(&other),
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(answer["code"], "idempotency_key_reused");

    let (status, answer) = user
        .send(Method::POST, "/api/v1/progress-events", None, Some(&other))
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(answer["code"], "missing_idempotency_key");
}

#[sqlx::test]
async fn a_repeated_create_makes_one_journey(pool: PgPool) {
    let app = server(&pool);
    let user = owner(&app).await;
    let (key, body) = (Uuid::now_v7(), course());
    for _ in 0..2 {
        let (status, _) = user
            .send(Method::POST, "/api/v1/journeys", Some(key), Some(&body))
            .await;
        assert_eq!(status, StatusCode::CREATED);
    }
    let (_, list) = user.get("/api/v1/journeys").await;
    assert_eq!(list["items"].as_array().unwrap().len(), 1);
}

#[sqlx::test]
async fn set_and_correct_need_the_latest_revision(pool: PgPool) {
    let app = server(&pool);
    let user = owner(&app).await;
    let book = user
        .create(measured("pages", "pages", "125", Some("350")))
        .await;

    let (status, logged) = user.log(&book, "set", "140").await;
    assert_eq!(status, StatusCode::CREATED, "{logged}");
    assert_eq!(logged["journey"]["metric"]["current"], "140");
    assert_eq!(logged["journey"]["today"]["credit"], "15");

    // Still looking at the old page number.
    let (status, answer) = user.log(&book, "set", "130").await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(answer["code"], "stale_revision");

    // Adding does not care what was on screen.
    let (status, _) = user.log(&book, "add", "5").await;
    assert_eq!(status, StatusCode::CREATED);

    let (_, now) = user.get(&path(&book)).await;
    let (status, logged) = user.log(&now, "correct", "100").await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(logged["journey"]["metric"]["current"], "100");
    assert_eq!(
        logged["journey"]["today"]["credit"], "20",
        "a correction is not work"
    );
}

#[sqlx::test]
async fn undo_and_edit_keep_the_history(pool: PgPool) {
    let app = server(&pool);
    let user = owner(&app).await;
    let journey = user.create(course()).await;

    let (_, first) = user.log(&journey, "add", "4").await;
    let mut edit = entry(&first["journey"], "add", "2");
    edit["replaces_id"] = first["event"]["id"].clone();
    let (status, edited) = user.post("/api/v1/progress-events", edit).await;
    assert_eq!(status, StatusCode::CREATED, "{edited}");
    assert_eq!(edited["journey"]["metric"]["current"], "28");
    assert_eq!(
        edited["event"]["occurred_at"],
        first["event"]["occurred_at"]
    );

    let void = format!(
        "/api/v1/progress-events/{}/void",
        edited["event"]["id"].as_str().unwrap()
    );
    for _ in 0..2 {
        let (status, undone) = user
            .send(Method::POST, &void, Some(Uuid::now_v7()), None)
            .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(undone["metric"]["current"], "26");
    }

    let (_, history) = user.get(&format!("{}/history", path(&journey))).await;
    let mut reasons: Vec<_> = history["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["voided"].as_str().unwrap().to_owned())
        .collect();
    reasons.sort();
    assert_eq!(reasons, ["edit", "undo"]);
}

#[sqlx::test]
async fn history_comes_in_pages_newest_first(pool: PgPool) {
    let app = server(&pool);
    let user = owner(&app).await;
    let journey = user.create(course()).await;
    for _ in 0..3 {
        user.log(&journey, "add", "1").await;
    }
    let base = format!("{}/history", path(&journey));
    let (_, first) = user.get(&format!("{base}?limit=2")).await;
    assert_eq!(first["items"][0]["value_after"], "29");
    assert_eq!(first["items"][1]["value_after"], "28");
    let cursor = first["next_cursor"].as_str().unwrap();
    let (_, rest) = user.get(&format!("{base}?limit=2&cursor={cursor}")).await;
    assert_eq!(rest["items"][0]["value_after"], "27");
    assert_eq!(rest["next_cursor"], Value::Null);
}

#[sqlx::test]
async fn each_method_has_its_own_rules(pool: PgPool) {
    let app = server(&pool);
    let user = owner(&app).await;

    let habit = user
        .create(measured("habit", "times", "0", Some("9")))
        .await;
    assert_eq!(habit["metric"]["target_value"], Value::Null);
    assert_eq!(habit["metric"]["percent"], Value::Null);

    let manual = user.create(measured("percentage", "%", "40", None)).await;
    assert_eq!(manual["metric"]["target_value"], "100");
    let (status, _) = user.log(&manual, "add", "5").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let (status, _) = user.log(&manual, "set", "101").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let (status, _) = user.log(&manual, "set", "55.5").await;
    assert_eq!(status, StatusCode::CREATED);

    let time = user
        .create(measured("time", "minutes", "0", Some("6000")))
        .await;
    let (status, _) = user.log(&time, "add", "1.5").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "whole minutes");

    let custom = user
        .create(measured("custom", "km", "0", Some("100")))
        .await;
    let (status, logged) = user.log(&custom, "add", "2.25").await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(logged["journey"]["metric"]["current"], "2.25");

    let mut future = entry(&custom, "add", "1");
    future["occurred_at"] = "2999-01-01T00:00:00Z".into();
    let (status, answer) = user.post("/api/v1/progress-events", future).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(answer["errors"][0]["field"], "occurred_at");
}

#[sqlx::test]
async fn editing_replaces_details_and_versions_the_plan(pool: PgPool) {
    let app = server(&pool);
    let user = owner(&app).await;
    let journey = user.create(course()).await;

    let mut details = course()["details"].clone();
    details["name"] = "Editing, part two".into();
    details["category"] = Value::Null;
    details["schedule"] = Value::Null;
    let body = json!({ "base_revision": journey["revision"], "details": details });
    let (status, updated) = user
        .send(
            Method::PUT,
            &path(&journey),
            Some(Uuid::now_v7()),
            Some(&body),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{updated}");
    assert_eq!(updated["name"], "Editing, part two");
    assert_eq!(updated["category"], Value::Null);
    assert_eq!(updated["schedule"], Value::Null);
    assert_eq!(updated["today"]["scheduled"], false);
    assert_eq!(
        updated["metric"]["revision"], journey["metric"]["revision"],
        "the metric did not change"
    );

    let (status, answer) = user
        .send(
            Method::PUT,
            &path(&journey),
            Some(Uuid::now_v7()),
            Some(&body),
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(answer["code"], "stale_revision");

    let (_, categories) = user.get("/api/v1/categories").await;
    assert_eq!(categories["items"], json!([]));
}

#[sqlx::test]
async fn status_changes_record_pauses(pool: PgPool) {
    let app = server(&pool);
    let user = owner(&app).await;
    let mut journey = user.create(course()).await;
    let transitions = format!("{}/transitions", path(&journey));

    for to in ["paused", "active", "completed"] {
        let (status, next) = user
            .post(
                &transitions,
                json!({ "to": to, "base_revision": journey["revision"] }),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{next}");
        journey = next;
    }
    assert_ne!(journey["completed_at"], Value::Null);
    let (status, answer) = user
        .post(
            &transitions,
            json!({ "to": "paused", "base_revision": journey["revision"] }),
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(answer["code"], "invalid_transition");

    // Paused and resumed on the same day: no day counts as paused.
    let pauses: i64 = sqlx::query_scalar("SELECT count(*) FROM journey_pauses")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(pauses, 0);
}

#[sqlx::test]
async fn a_second_measure_is_tracked_separately(pool: PgPool) {
    let app = server(&pool);
    let user = owner(&app).await;
    let journey = user.create(course()).await;

    let metric = json!({
        "method": "time", "unit_label": "minutes", "start_value": "0", "target_value": null
    });
    let (status, with) = user
        .post(&format!("{}/metrics", path(&journey)), metric)
        .await;
    assert_eq!(status, StatusCode::CREATED, "{with}");
    let extra = with["other_metrics"][0]["id"].as_str().unwrap().to_owned();

    let mut add = entry(&journey, "add", "45");
    add["metric_id"] = extra.clone().into();
    let (_, logged) = user.post("/api/v1/progress-events", add).await;
    assert_eq!(logged["journey"]["other_metrics"][0]["current"], "45");
    assert_eq!(logged["journey"]["metric"]["current"], "26");
    assert_eq!(logged["journey"]["today"]["credit"], "0");

    let remove = |id: String| {
        let user = &user;
        async move {
            user.send(
                Method::DELETE,
                &format!("/api/v1/metrics/{id}"),
                Some(Uuid::now_v7()),
                None,
            )
            .await
        }
    };
    let primary = journey["metric"]["id"].as_str().unwrap().to_owned();
    assert_eq!(remove(primary).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    let (status, without) = remove(extra).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(without["other_metrics"], json!([]));
}

#[sqlx::test]
async fn nobody_reaches_another_users_journeys(pool: PgPool) {
    let app = server(&pool);
    let asha = owner(&app).await;
    let ben = account(&app, "ben@example.com", false).await;
    let journey = asha.create(course()).await;
    let (_, logged) = asha.log(&journey, "add", "1").await;
    let event = logged["event"]["id"].as_str().unwrap();

    let (_, list) = ben.get("/api/v1/journeys").await;
    assert_eq!(list["items"], json!([]));
    for url in [path(&journey), format!("{}/history", path(&journey))] {
        assert_eq!(ben.get(&url).await.0, StatusCode::NOT_FOUND, "{url}");
    }
    assert_eq!(ben.log(&journey, "add", "1").await.0, StatusCode::NOT_FOUND);
    let void = format!("/api/v1/progress-events/{event}/void");
    for (method, url) in [(Method::POST, void), (Method::DELETE, path(&journey))] {
        let (status, _) = ben.send(method, &url, Some(Uuid::now_v7()), None).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{url}");
    }
    let (_, now) = asha.get(&path(&journey)).await;
    assert_eq!(now["metric"]["current"], "27");
}

#[sqlx::test]
async fn a_deleted_journey_is_gone(pool: PgPool) {
    let app = server(&pool);
    let user = owner(&app).await;
    let journey = user.create(course()).await;
    let key = Uuid::now_v7();
    for _ in 0..2 {
        let (status, _) = user
            .send(Method::DELETE, &path(&journey), Some(key), None)
            .await;
        assert_eq!(status, StatusCode::NO_CONTENT);
    }
    assert_eq!(user.get(&path(&journey)).await.0, StatusCode::NOT_FOUND);
    assert_eq!(
        user.log(&journey, "add", "1").await.0,
        StatusCode::NOT_FOUND
    );
}

#[sqlx::test]
async fn covers_are_checked_and_private(pool: PgPool) {
    let app = server(&pool);
    let asha = owner(&app).await;
    let ben = account(&app, "ben@example.com", false).await;
    let jpeg = STANDARD.encode([0xFF, 0xD8, 0xFF, 0xE0, 1, 2, 3]);

    let pretend = json!({ "content_type": "image/png", "data": jpeg });
    let (status, _) = asha.post("/api/v1/files", pretend).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let huge = json!({
        "content_type": "image/jpeg",
        "data": STANDARD.encode(vec![0xFF; 701 * 1024]),
    });
    let (status, _) = asha.post("/api/v1/files", huge).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    let upload = json!({ "content_type": "image/jpeg", "data": jpeg });
    let (status, file) = asha.post("/api/v1/files", upload).await;
    assert_eq!(status, StatusCode::CREATED, "{file}");
    let url = format!("/api/v1/files/{}", file["id"].as_str().unwrap());
    let (_, back) = asha.get(&url).await;
    assert_eq!(back["data"], jpeg.as_str());
    assert_eq!(ben.get(&url).await.0, StatusCode::NOT_FOUND);

    let mut stolen = course();
    stolen["details"]["cover_file_id"] = file["id"].clone();
    let (status, answer) = ben.post("/api/v1/journeys", stolen.clone()).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{answer}");
    assert_eq!(asha.create(stolen).await["cover_file_id"], file["id"]);
}
