#![allow(clippy::unwrap_used)]

mod common;

use std::io::{Cursor, Read};

use axum::{
    Router,
    http::{Method, StatusCode},
};
use common::{User, account, course, owner, path, server};
use momentum_server::services::export::{LEFT_OUT, TABLES};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

/// The names and contents of the files in a zip.
fn unzip(bytes: Vec<u8>) -> Vec<(String, Vec<u8>)> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    (0..zip.len())
        .map(|index| {
            let mut file = zip.by_index(index).unwrap();
            let mut content = Vec::new();
            file.read_to_end(&mut content).unwrap();
            (file.name().unwrap().into_owned(), content)
        })
        .collect()
}

async fn export(user: &User<'_>) -> (Vec<(String, Vec<u8>)>, Value) {
    let (status, _, bytes) = user.bytes("/api/v1/export").await;
    assert_eq!(status, StatusCode::OK);
    let files = unzip(bytes);
    let data = &files
        .iter()
        .find(|(name, _)| name == "data.json")
        .unwrap()
        .1;
    let data = serde_json::from_slice(data).unwrap();
    (files, data)
}

/// A journey with a logged amount and a journal entry with a file.
async fn fill(user: &User<'_>) -> Value {
    let journey = user.create(course()).await;
    user.log(&journey, "add", "3").await;
    let (status, entry) = user
        .post(
            "/api/v1/journal",
            json!({ "journey_id": journey["id"], "body": "=notes" }),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{entry}");
    let files = format!("/api/v1/journal/{}/files", entry["id"].as_str().unwrap());
    let (status, answer) = user
        .post(&files, json!({ "name": "plan.txt", "data": "aGVsbG8=" }))
        .await;
    assert!(status.is_success(), "{answer}");
    journey
}

#[sqlx::test]
async fn every_table_of_a_persons_rows_is_exported_or_left_out_on_purpose(pool: PgPool) {
    let owned: Vec<String> = sqlx::query_scalar(
        "SELECT table_name::text FROM information_schema.columns
         WHERE table_schema = 'public' AND column_name = 'user_id'",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    for table in owned {
        let listed = TABLES.iter().any(|(name, _)| *name == table);
        assert!(
            listed || LEFT_OUT.contains(&table.as_str()),
            "{table} is not in the export"
        );
    }
}

#[sqlx::test]
async fn an_export_holds_your_data_and_uploads_and_no_secrets(pool: PgPool) {
    let app: Router = server(&pool);
    let user = owner(&app).await;
    fill(&user).await;
    let other = account(&app, "other@example.com", false).await;
    let mut theirs = course();
    theirs["details"]["name"] = "Someone else's".into();
    other.create(theirs).await;

    let (files, data) = export(&user).await;
    assert_eq!(data["users"][0]["email"], "owner@example.com");
    assert_eq!(data["journeys"].as_array().unwrap().len(), 1);
    assert_eq!(data["progress_events"][0]["amount"].as_f64(), Some(3.0));
    let attachment = data["attachments"][0]["id"].as_str().unwrap();
    let stored = files
        .iter()
        .find(|(name, _)| *name == format!("files/{attachment}"))
        .unwrap();
    assert_eq!(stored.1, b"hello");

    let text = data.to_string();
    for secret in [
        "password",
        "token_hash",
        "other@example.com",
        "Someone else",
    ] {
        assert!(!text.contains(secret), "{secret}");
    }
}

#[sqlx::test]
async fn one_journey_exports_as_json_or_csv_to_its_owner_only(pool: PgPool) {
    let app = server(&pool);
    let user = owner(&app).await;
    let journey = fill(&user).await;
    let export = format!("{}/export", path(&journey));

    let (status, data) = user.get(&export).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(data["journeys"][0]["name"], "Video editing course");
    assert_eq!(data["journal_entries"][0]["body"], "=notes");
    assert_eq!(data["users"], Value::Null);

    let (status, content_type, csv) = user.bytes(&format!("{export}?format=csv")).await;
    assert_eq!(
        (status, content_type.as_str()),
        (StatusCode::OK, "text/csv; charset=utf-8")
    );
    let csv = String::from_utf8(csv).unwrap();
    assert!(csv.starts_with("date,time_utc,"), "{csv}");
    assert!(csv.contains(",videos,add,3"), "{csv}");

    let (status, _) = user.get(&format!("{export}?format=xml")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let other = account(&app, "other@example.com", false).await;
    let (status, _) = other.get(&export).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = other
        .get(&format!("/api/v1/journeys/{}/export", Uuid::now_v7()))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = other.send(Method::GET, &export, None, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
