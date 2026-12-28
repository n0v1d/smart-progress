//! Asks the server once a minute whether there is something to say, and shows it
//! as a system notification. It runs here, not in the web page, so that it keeps
//! going while the window is minimised.

use std::{collections::BTreeMap, thread, time::Duration};

use serde::Deserialize;
use serde_json::json;
use tauri::{AppHandle, Manager, Runtime};

use crate::{
    config_store::{ConfigStore, ServerConfig},
    http::{Api, ApiRequest, ApiResponse},
    platform,
    session::Session,
};

const EVERY: Duration = Duration::from_secs(60);

#[derive(Debug, Deserialize, PartialEq)]
struct Item {
    id: String,
    title: String,
    body: String,
}

#[derive(Debug, Deserialize)]
struct Delivery {
    items: Vec<Item>,
}

fn items(response: &ApiResponse) -> Vec<Item> {
    if response.status != 200 {
        return Vec::new();
    }
    serde_json::from_str::<Delivery>(&response.body).map_or_else(|_| Vec::new(), |d| d.items)
}

fn post(path: &str, body: Option<String>) -> ApiRequest {
    ApiRequest {
        method: "POST".into(),
        path: path.into(),
        headers: body
            .is_some()
            .then(|| ("content-type".into(), "application/json".into()))
            .into_iter()
            .collect::<BTreeMap<_, _>>(),
        body,
    }
}

async fn send<R: Runtime>(
    app: &AppHandle<R>,
    config: &ServerConfig,
    request: ApiRequest,
) -> Option<ApiResponse> {
    app.state::<Session>()
        .send(&app.state::<Api>(), config, request)
        .await
        .ok()
}

async fn check<R: Runtime>(app: &AppHandle<R>) {
    let Some(config) = app.state::<ConfigStore>().get() else {
        return;
    };
    // Failures are silent: the next minute tries again.
    let Some(response) = send(app, &config, post("/api/v1/notifications/deliver", None)).await
    else {
        return;
    };
    let items = items(&response);
    if items.is_empty() {
        return;
    }
    for item in &items {
        platform::tray::notify(app, &item.title, &item.body);
    }
    let ids: Vec<_> = items.iter().map(|item| &item.id).collect();
    let shown = post(
        "/api/v1/notifications/shown",
        Some(json!({ "ids": ids }).to_string()),
    );
    send(app, &config, shown).await;
}

pub fn start<R: Runtime>(app: AppHandle<R>) {
    thread::spawn(move || {
        loop {
            thread::sleep(EVERY);
            tauri::async_runtime::block_on(check(&app));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_only_a_successful_answer() {
        let answer = |status, body: &str| ApiResponse {
            status,
            headers: BTreeMap::new(),
            body: body.into(),
        };
        let body = r#"{"items":[{"id":"a","title":"T","body":"B","kind":"streak"}]}"#;
        assert_eq!(items(&answer(200, body)).len(), 1);
        assert!(items(&answer(401, body)).is_empty());
        assert!(items(&answer(200, "<html>")).is_empty());
    }
}
