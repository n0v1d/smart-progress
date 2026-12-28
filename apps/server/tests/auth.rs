//! Accounts and sessions, against a real database. See `api.rs` for setup.

#![allow(clippy::unwrap_used)]

use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use http_body_util::BodyExt;
use momentum_server::{AppState, app, config::AuthConfig, db, services::accounts};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

const SETUP_CODE: &str = "test-setup-code-123456";
const PASSWORD: &str = "a long test password";

fn server(pool: &PgPool) -> Router {
    configured(pool, false)
}

fn configured(pool: &PgPool, registration_enabled: bool) -> Router {
    app(AppState::new(
        pool.clone(),
        AuthConfig {
            bootstrap_token: Some(SETUP_CODE.into()),
            registration_enabled,
            trusted_proxies: Vec::new(),
        },
    ))
}

async fn call(
    app: &Router,
    method: Method,
    path: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut request = Request::builder().method(method).uri(path);
    if let Some(token) = token {
        request = request.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    let body = match body {
        Some(body) => {
            request = request.header(header::CONTENT_TYPE, "application/json");
            Body::from(body.to_string())
        }
        None => Body::empty(),
    };
    let response = app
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

async fn post(app: &Router, path: &str, body: Value) -> (StatusCode, Value) {
    call(app, Method::POST, path, None, Some(body)).await
}

async fn get(app: &Router, path: &str, token: &str) -> (StatusCode, Value) {
    call(app, Method::GET, path, Some(token), None).await
}

fn device(name: &str) -> Value {
    json!({ "name": name, "platform": "macos", "app_version": "0.1.0" })
}

fn account(email: &str) -> Value {
    json!({
        "email": email,
        "password": PASSWORD,
        "display_name": "Test",
        "device": device("Laptop"),
    })
}

/// Creates the administrator and returns the sign-in answer.
async fn bootstrap(app: &Router) -> Value {
    let mut body = account("owner@example.com");
    body["setup_code"] = SETUP_CODE.into();
    let (status, answer) = post(app, "/api/v1/auth/bootstrap", body).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    answer
}

async fn login(app: &Router, name: &str) -> Value {
    let (status, answer) = post(
        app,
        "/api/v1/auth/login",
        json!({ "email": "OWNER@example.com", "password": PASSWORD, "device": device(name) }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    answer
}

async fn refresh(app: &Router, token: &Value) -> (StatusCode, Value) {
    post(
        app,
        "/api/v1/auth/refresh",
        json!({ "refresh_token": token }),
    )
    .await
}

fn access(answer: &Value) -> &str {
    answer["access_token"].as_str().unwrap()
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn the_first_account_needs_the_setup_code_and_exists_once(pool: PgPool) {
    let app = server(&pool);
    let (_, meta) = call(&app, Method::GET, "/api/v1/meta", None, None).await;
    assert_eq!(meta["setup_required"], true);

    let mut wrong = account("thief@example.com");
    wrong["setup_code"] = "not the code".into();
    let (status, body) = post(&app, "/api/v1/auth/bootstrap", wrong).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body["code"], "wrong_setup_code");

    let answer = bootstrap(&app).await;
    assert_eq!(answer["user"]["role"], "admin");
    assert_eq!(answer["user"]["timezone"], "Asia/Kolkata");
    assert_eq!(answer["user"]["onboarded_at"], Value::Null);

    let (_, meta) = call(&app, Method::GET, "/api/v1/meta", None, None).await;
    assert_eq!(meta["setup_required"], false);

    let mut again = account("second@example.com");
    again["setup_code"] = SETUP_CODE.into();
    let (status, body) = post(&app, "/api/v1/auth/bootstrap", again).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["code"], "already_set_up");
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn secrets_are_stored_only_as_hashes(pool: PgPool) {
    let answer = bootstrap(&server(&pool)).await;
    let stored: String = sqlx::query_scalar("SELECT password_hash FROM users")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(stored.starts_with("$argon2id$"));
    let plain: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM sessions s JOIN refresh_tokens r ON r.session_id = s.id
         WHERE s.access_token_hash = convert_to($1, 'UTF8')
            OR r.token_hash = convert_to($2, 'UTF8')",
    )
    .bind(access(&answer))
    .bind(answer["refresh_token"].as_str().unwrap())
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(plain, 0);
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn wrong_passwords_and_unknown_emails_look_the_same(pool: PgPool) {
    let app = server(&pool);
    bootstrap(&app).await;
    for email in ["owner@example.com", "nobody@example.com"] {
        let (status, body) = post(
            &app,
            "/api/v1/auth/login",
            json!({ "email": email, "password": "wrong password", "device": device("x") }),
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(body["code"], "invalid_credentials");
    }
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn repeated_password_guesses_are_slowed_down(pool: PgPool) {
    let app = server(&pool);
    bootstrap(&app).await;
    let guess = json!({ "email": "owner@example.com", "password": "guess", "device": device("x") });
    for _ in 0..10 {
        let (status, _) = post(&app, "/api/v1/auth/login", guess.clone()).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }
    let (status, body) = post(&app, "/api/v1/auth/login", guess).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(body["code"], "rate_limited");
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn registration_is_closed_unless_enabled(pool: PgPool) {
    bootstrap(&server(&pool)).await;
    let (status, body) = post(
        &server(&pool),
        "/api/v1/auth/register",
        account("friend@example.com"),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body["code"], "registration_closed");

    let open = configured(&pool, true);
    let (status, body) = post(
        &open,
        "/api/v1/auth/register",
        account("friend@example.com"),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["user"]["role"], "member");

    let (status, body) = post(
        &open,
        "/api/v1/auth/register",
        account("Friend@Example.com"),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["code"], "email_taken");
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn refreshing_replaces_both_tokens(pool: PgPool) {
    let app = server(&pool);
    let first = bootstrap(&app).await;

    let (status, second) = refresh(&app, &first["refresh_token"]).await;
    assert_eq!(status, StatusCode::OK);
    assert_ne!(second["refresh_token"], first["refresh_token"]);

    assert_eq!(
        get(&app, "/api/v1/me", access(&first)).await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        get(&app, "/api/v1/me", access(&second)).await.0,
        StatusCode::OK
    );
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn a_lost_refresh_answer_can_be_retried(pool: PgPool) {
    let app = server(&pool);
    let first = bootstrap(&app).await;
    let (_, lost) = refresh(&app, &first["refresh_token"]).await;

    let (status, retried) = refresh(&app, &first["refresh_token"]).await;
    assert_eq!(status, StatusCode::OK);
    // The token from the lost answer no longer works, but nothing is revoked.
    assert_eq!(
        refresh(&app, &lost["refresh_token"]).await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        refresh(&app, &retried["refresh_token"]).await.0,
        StatusCode::OK
    );
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn an_old_refresh_token_signs_the_device_out(pool: PgPool) {
    let app = server(&pool);
    let first = bootstrap(&app).await;
    let (_, second) = refresh(&app, &first["refresh_token"]).await;
    let (_, third) = refresh(&app, &second["refresh_token"]).await;

    // Two generations old: someone kept a copy.
    assert_eq!(
        refresh(&app, &first["refresh_token"]).await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        refresh(&app, &third["refresh_token"]).await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        get(&app, "/api/v1/me", access(&third)).await.0,
        StatusCode::UNAUTHORIZED
    );
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn the_grace_period_ends(pool: PgPool) {
    let app = server(&pool);
    let first = bootstrap(&app).await;
    refresh(&app, &first["refresh_token"]).await;
    sqlx::query("UPDATE refresh_tokens SET used_at = used_at - interval '2 minutes'")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        refresh(&app, &first["refresh_token"]).await.0,
        StatusCode::UNAUTHORIZED
    );
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn expired_tokens_stop_working(pool: PgPool) {
    let app = server(&pool);
    let answer = bootstrap(&app).await;
    sqlx::query("UPDATE sessions SET access_expires_at = now() - interval '1 second'")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        get(&app, "/api/v1/me", access(&answer)).await.0,
        StatusCode::UNAUTHORIZED
    );

    sqlx::query("UPDATE refresh_tokens SET expires_at = now() - interval '1 second'")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        refresh(&app, &answer["refresh_token"]).await.0,
        StatusCode::UNAUTHORIZED
    );
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn signing_out_ends_one_device_or_all(pool: PgPool) {
    let app = server(&pool);
    let laptop = bootstrap(&app).await;
    let desktop = login(&app, "Desktop").await;

    let logout = "/api/v1/auth/logout";
    let (status, _) = call(&app, Method::POST, logout, Some(access(&laptop)), None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(
        get(&app, "/api/v1/me", access(&laptop)).await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        refresh(&app, &laptop["refresh_token"]).await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        get(&app, "/api/v1/me", access(&desktop)).await.0,
        StatusCode::OK
    );

    let other = login(&app, "Other").await;
    let all = "/api/v1/auth/logout-all";
    let (status, _) = call(&app, Method::POST, all, Some(access(&desktop)), None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    for answer in [&desktop, &other] {
        assert_eq!(
            get(&app, "/api/v1/me", access(answer)).await.0,
            StatusCode::UNAUTHORIZED
        );
    }
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn devices_can_be_listed_renamed_and_revoked(pool: PgPool) {
    let app = server(&pool);
    let laptop = bootstrap(&app).await;
    let desktop = login(&app, "Desktop").await;
    let token = access(&laptop);

    let (_, list) = get(&app, "/api/v1/devices", token).await;
    let items = list["items"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    let current: Vec<_> = items.iter().filter(|d| d["current"] == true).collect();
    assert_eq!(current.len(), 1);
    assert_eq!(current[0]["id"], laptop["device_id"]);

    let path = format!("/api/v1/devices/{}", desktop["device_id"].as_str().unwrap());
    let rename = Some(json!({ "name": "Windows laptop" }));
    let (status, _) = call(&app, Method::PATCH, &path, Some(token), rename).await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    for _ in 0..2 {
        let (status, _) = call(&app, Method::DELETE, &path, Some(token), None).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
    }
    assert_eq!(
        get(&app, "/api/v1/me", access(&desktop)).await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        refresh(&app, &desktop["refresh_token"]).await.0,
        StatusCode::UNAUTHORIZED
    );
    let (_, list) = get(&app, "/api/v1/devices", token).await;
    assert_eq!(list["items"].as_array().unwrap().len(), 1);
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn signing_in_again_on_a_device_does_not_duplicate_it(pool: PgPool) {
    let app = server(&pool);
    let laptop = bootstrap(&app).await;
    let mut same = device("Renamed by the app");
    same["id"] = laptop["device_id"].clone();
    let (_, again) = post(
        &app,
        "/api/v1/auth/login",
        json!({ "email": "owner@example.com", "password": PASSWORD, "device": same }),
    )
    .await;
    assert_eq!(again["device_id"], laptop["device_id"]);
    assert_eq!(
        get(&app, "/api/v1/me", access(&laptop)).await.0,
        StatusCode::UNAUTHORIZED
    );
    let (_, list) = get(&app, "/api/v1/devices", access(&again)).await;
    assert_eq!(list["items"].as_array().unwrap().len(), 1);
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn one_user_cannot_touch_anothers_devices(pool: PgPool) {
    let app = configured(&pool, true);
    let owner = bootstrap(&app).await;
    let (_, friend) = post(&app, "/api/v1/auth/register", account("friend@example.com")).await;
    let path = format!("/api/v1/devices/{}", owner["device_id"].as_str().unwrap());

    let rename = Some(json!({ "name": "Mine now" }));
    let (status, _) = call(&app, Method::PATCH, &path, Some(access(&friend)), rename).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = call(&app, Method::DELETE, &path, Some(access(&friend)), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Nor borrow the device id when signing in.
    let mut stolen = device("Borrowed");
    stolen["id"] = owner["device_id"].clone();
    let (_, signed_in) = post(
        &app,
        "/api/v1/auth/login",
        json!({ "email": "friend@example.com", "password": PASSWORD, "device": stolen }),
    )
    .await;
    assert_ne!(signed_in["device_id"], owner["device_id"]);

    let (status, me) = get(&app, "/api/v1/me", access(&owner)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(me["email"], "owner@example.com");
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn preferences_are_validated_and_saved(pool: PgPool) {
    let app = server(&pool);
    let answer = bootstrap(&app).await;
    let token = access(&answer);
    let patch = |body: Value| call(&app, Method::PATCH, "/api/v1/me", Some(token), Some(body));

    let (status, body) = patch(json!({ "timezone": "Mars/Olympus" })).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["errors"][0]["field"], "timezone");
    let (status, _) = patch(json!({ "working_days": 0 })).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    // Nobody can make themselves an administrator.
    let (status, _) = patch(json!({ "role": "admin" })).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, me) = patch(json!({
        "timezone": "Europe/London",
        "working_days": 31,
        "active_limit": 3,
        "theme": "dark",
        "onboarding_complete": true,
    }))
    .await;
    assert_eq!(status, StatusCode::OK, "{me}");
    assert_eq!(me["working_days"], 31);
    assert_eq!(me["theme"], "dark");
    assert!(me["onboarded_at"].is_string());
    let (_, saved) = get(&app, "/api/v1/me", token).await;
    assert_eq!(saved, me);
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn changing_the_password_signs_other_devices_out(pool: PgPool) {
    let app = server(&pool);
    let laptop = bootstrap(&app).await;
    let desktop = login(&app, "Desktop").await;
    let change = |current: &str| {
        call(
            &app,
            Method::POST,
            "/api/v1/me/password",
            Some(access(&laptop)),
            Some(json!({ "current_password": current, "new_password": "another long password" })),
        )
    };

    let (status, body) = change("wrong").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["errors"][0]["field"], "current_password");

    assert_eq!(change(PASSWORD).await.0, StatusCode::NO_CONTENT);
    assert_eq!(
        get(&app, "/api/v1/me", access(&laptop)).await.0,
        StatusCode::OK
    );
    assert_eq!(
        get(&app, "/api/v1/me", access(&desktop)).await.0,
        StatusCode::UNAUTHORIZED
    );
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn the_server_owner_can_reset_a_password(pool: PgPool) {
    let app = server(&pool);
    let before = bootstrap(&app).await;
    let temporary = accounts::reset_password(&pool, "owner@example.com")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        get(&app, "/api/v1/me", access(&before)).await.0,
        StatusCode::UNAUTHORIZED
    );
    let (status, _) = post(
        &app,
        "/api/v1/auth/login",
        json!({ "email": "owner@example.com", "password": temporary, "device": device("x") }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        accounts::reset_password(&pool, "nobody@example.com")
            .await
            .unwrap()
            .is_none()
    );
}

#[sqlx::test(migrator = "db::MIGRATOR")]
async fn account_endpoints_need_a_token(pool: PgPool) {
    let app = server(&pool);
    for (method, path) in [
        (Method::GET, "/api/v1/me"),
        (Method::GET, "/api/v1/devices"),
        (Method::POST, "/api/v1/auth/logout-all"),
    ] {
        let (status, body) = call(&app, method, path, None, None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(body["code"], "not_signed_in");
    }
}
