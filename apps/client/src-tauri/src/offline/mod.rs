//! Working without the server. What was read is kept and shown again; the
//! changes that can safely wait are queued and sent in order later, under the
//! same idempotency key, so nothing is applied twice.
//!
//! Queued: logging progress (and undoing it), ticking tasks, journal entries and
//! the focus timer. Everything else needs the server.

mod preview;
mod store;
mod timer;

use std::{
    collections::{BTreeMap, BTreeSet},
    future::Future,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
};

use chrono::{DateTime, SecondsFormat, Utc};
use rust_decimal::Decimal;
use serde::Serialize;
use serde_json::{Value, json};
use tokio::sync::Mutex;

use self::{
    store::{Operation, Store},
    timer::LocalSession,
};
use crate::{
    config_store::ServerConfig,
    http::{Api, ApiRequest, ApiResponse, HttpError},
    session::Session,
};

const SESSIONS: &str = "/api/v1/focus-sessions";
const CURRENT: &str = "/api/v1/focus-sessions/current";
/// What is fetched ahead, so that it is there when the connection is not.
const AHEAD: [&str; 14] = [
    "/api/v1/me",
    "/api/v1/journeys",
    "/api/v1/categories",
    "/api/v1/today",
    "/api/v1/dashboard",
    "/api/v1/heatmap",
    "/api/v1/ideas",
    CURRENT,
    SESSIONS,
    "/api/v1/journal?limit=30",
    "/api/v1/timeline?limit=50",
    "/api/v1/notifications",
    "/api/v1/progression",
    "/api/v1/reminders",
];
/// A request refused by the server this often stops being retried by itself.
const ATTEMPTS: i64 = 5;
const MOST_REFRESHED: usize = 200;

/// The signed-in way to the server.
pub trait Remote: Sync {
    fn send(
        &self,
        request: ApiRequest,
    ) -> impl Future<Output = Result<ApiResponse, HttpError>> + Send;
}

pub struct Live<'a> {
    pub api: &'a Api,
    pub session: &'a Session,
    pub config: &'a ServerConfig,
}

impl Remote for Live<'_> {
    async fn send(&self, request: ApiRequest) -> Result<ApiResponse, HttpError> {
        self.session.send(self.api, self.config, request).await
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Waiting {
    pub id: String,
    pub label: String,
    /// `pending`, `conflict` or `failed`.
    pub state: String,
    pub message: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncStatus {
    pub online: bool,
    pub waiting: Vec<Waiting>,
    /// Grows when what is on screen may be out of date.
    pub version: u64,
}

pub struct Offline {
    directory: PathBuf,
    open: Mutex<Option<(String, Arc<Store>)>>,
    /// One sender at a time keeps the order.
    sending: Mutex<()>,
    online: AtomicBool,
    version: AtomicU64,
}

#[derive(Debug, PartialEq, Eq)]
enum Kind {
    Entry,
    Undo(String),
    Task(String),
    Journal,
    Focus(String, String),
}

fn cache(error: sqlx::Error) -> HttpError {
    HttpError::Cache(error.to_string())
}

fn lost(error: &HttpError) -> bool {
    matches!(error, HttpError::Unreachable(_) | HttpError::Timeout)
}

/// A proxy answering for a server that is not there.
fn away(status: u16) -> bool {
    matches!(status, 502..=504 | 520..=530)
}

fn stamp(at: DateTime<Utc>) -> String {
    at.to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn get(path: &str) -> ApiRequest {
    ApiRequest {
        method: "GET".into(),
        path: path.into(),
        ..ApiRequest::default()
    }
}

fn answer(status: u16, body: &Value, mark: Option<&str>) -> ApiResponse {
    let mut headers = BTreeMap::from([("content-type".into(), "application/json".into())]);
    if let Some(mark) = mark {
        headers.insert(mark.into(), "1".into());
    }
    ApiResponse {
        status,
        headers,
        body: body.to_string(),
    }
}

fn path_of(request: &ApiRequest) -> &str {
    request.path.split('?').next().unwrap_or_default()
}

fn body_of(request: &ApiRequest) -> Value {
    request
        .body
        .as_deref()
        .and_then(|body| serde_json::from_str(body).ok())
        .unwrap_or(Value::Null)
}

/// Which of the changes that can wait this is, if any.
fn classify(request: &ApiRequest) -> Option<Kind> {
    if request.method != "POST" {
        return None;
    }
    let parts: Vec<&str> = path_of(request).split('/').skip(3).collect();
    match parts.as_slice() {
        ["progress-events"] => body_of(request)["replaces_id"]
            .is_null()
            .then_some(Kind::Entry),
        ["progress-events", id, "void"] => Some(Kind::Undo((*id).into())),
        ["tasks", id, "completion"] => Some(Kind::Task((*id).into())),
        ["journal"] => Some(Kind::Journal),
        ["focus-sessions", id, action @ ("pause" | "resume" | "stop")] => {
            Some(Kind::Focus((*id).into(), (*action).into()))
        }
        _ => None,
    }
}

/// Writes down when it happened, before it is first sent, so that sending it
/// later, or again, says the same thing.
fn dated(request: &mut ApiRequest, kind: &Kind, now: DateTime<Utc>) {
    let mut body = body_of(request);
    match kind {
        Kind::Entry if body["on"].is_null() && body["occurred_at"].is_null() => {
            body["occurred_at"] = stamp(now).into();
        }
        Kind::Task(_) | Kind::Journal => body["at"] = stamp(now).into(),
        Kind::Focus(_, action) if action == "stop" => body["at"] = stamp(now).into(),
        Kind::Focus(..) => {
            request.path = format!("{}?at={}", path_of(request), stamp(now));
            return;
        }
        _ => return,
    }
    request.body = Some(body.to_string());
}

fn file_name(config: &ServerConfig, user: &str) -> String {
    let safe = |text: &str| {
        text.chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
            .take(64)
            .collect::<String>()
    };
    format!(
        "offline-{}-{}.sqlite",
        safe(&config.instance_id),
        safe(user)
    )
}

impl Offline {
    pub fn new(directory: PathBuf) -> Self {
        Self {
            directory,
            open: Mutex::new(None),
            sending: Mutex::new(()),
            online: AtomicBool::new(true),
            version: AtomicU64::new(0),
        }
    }

    /// The signed-in account's file. `None` before anyone has signed in.
    async fn store(&self, config: &ServerConfig) -> Result<Option<Arc<Store>>, HttpError> {
        let Some(user) = config.user_id.as_deref() else {
            return Ok(None);
        };
        let name = file_name(config, user);
        let mut open = self.open.lock().await;
        if let Some((current, store)) = open.as_ref()
            && *current == name
        {
            return Ok(Some(store.clone()));
        }
        let store = Arc::new(
            Store::open(&self.directory.join(&name))
                .await
                .map_err(cache)?,
        );
        *open = Some((name, store.clone()));
        Ok(Some(store))
    }

    fn changed(&self) {
        self.version.fetch_add(1, Ordering::SeqCst);
    }

    fn online(&self) -> bool {
        self.online.load(Ordering::SeqCst)
    }

    fn set_online(&self, online: bool) {
        if self.online.swap(online, Ordering::SeqCst) != online {
            self.changed();
        }
    }

    /// Handles a request from the screens.
    pub async fn handle(
        &self,
        remote: &impl Remote,
        config: &ServerConfig,
        request: ApiRequest,
    ) -> Result<ApiResponse, HttpError> {
        let Some(store) = self.store(config).await? else {
            return remote.send(request).await;
        };
        if request.method == "GET" {
            self.read(remote, &store, request).await
        } else {
            self.write(remote, &store, request).await
        }
    }

    async fn pending(&self, store: &Store) -> Result<bool, HttpError> {
        let queue = store.queue().await.map_err(cache)?;
        Ok(queue.iter().any(|op| op.state == "pending"))
    }

    async fn read(
        &self,
        remote: &impl Remote,
        store: &Store,
        request: ApiRequest,
    ) -> Result<ApiResponse, HttpError> {
        let path = request.path.clone();
        if path == CURRENT
            && let Some(session) = self.local(store).await?
        {
            let view = session.view(Utc::now(), None, "");
            return Ok(answer(200, &json!({ "session": view }), None));
        }
        // What is waiting goes first, so the answer includes it.
        if self.online() && self.pending(store).await? {
            self.send_queue(remote, store).await?;
        }
        let kept = store.response(&path).await.map_err(cache)?;
        if self.online() || kept.is_none() {
            match remote.send(request).await {
                Ok(response) if away(response.status) => self.set_online(false),
                Ok(response) => {
                    self.set_online(true);
                    if response.status == 200 && !path.starts_with("/api/v1/attachments") {
                        store
                            .save_response(&path, &response.body, Utc::now())
                            .await
                            .map_err(cache)?;
                    }
                    return Ok(response);
                }
                Err(error) if lost(&error) => self.set_online(false),
                Err(error) => return Err(error),
            }
        }
        let (body, saved_at) = kept.ok_or(HttpError::Offline)?;
        let mut body: Value = serde_json::from_str(&body).map_err(|_| HttpError::Offline)?;
        // A timer read earlier has been running since.
        if path == CURRENT && body["session"]["state"] == "running" {
            let elapsed = body["session"]["elapsed_s"].as_i64().unwrap_or(0);
            body["session"]["elapsed_s"] = (elapsed + (Utc::now() - saved_at).num_seconds()).into();
        }
        Ok(answer(200, &body, Some("x-momentum-cached")))
    }

    /// Sends a request that only the server can carry out.
    async fn must_reach(
        &self,
        remote: &impl Remote,
        request: ApiRequest,
    ) -> Result<ApiResponse, HttpError> {
        match remote.send(request).await {
            Ok(response) if away(response.status) => {
                self.set_online(false);
                Err(HttpError::Offline)
            }
            Ok(response) => {
                self.set_online(true);
                Ok(response)
            }
            Err(error) if lost(&error) => {
                self.set_online(false);
                Err(HttpError::Offline)
            }
            Err(error) => Err(error),
        }
    }

    async fn write(
        &self,
        remote: &impl Remote,
        store: &Store,
        mut request: ApiRequest,
    ) -> Result<ApiResponse, HttpError> {
        if request.method == "POST" && request.path == SESSIONS {
            return self.start_timer(remote, store, request).await;
        }
        let kind = classify(&request);
        if let Some(Kind::Focus(id, action)) = &kind
            && let Some(session) = self.local(store).await?
            && session.id == *id
        {
            return self
                .local_timer(remote, store, session, action, &request)
                .await;
        }
        let Some(kind) = kind else {
            if self.online() && self.pending(store).await? {
                self.send_queue(remote, store).await?;
            }
            return self.must_reach(remote, request).await;
        };
        let now = Utc::now();
        dated(&mut request, &kind, now);
        if self.online() {
            self.send_queue(remote, store).await?;
            // Anything still waiting must go before this does.
            if !self.pending(store).await? {
                match remote.send(request.clone()).await {
                    Ok(response) if !away(response.status) => return Ok(response),
                    Ok(_) => self.set_online(false),
                    Err(error) if lost(&error) => self.set_online(false),
                    Err(error) => return Err(error),
                }
            }
        }
        self.queue(store, &kind, request, now).await
    }

    /// Queues a change and shows what it will do.
    async fn queue(
        &self,
        store: &Store,
        kind: &Kind,
        request: ApiRequest,
        now: DateTime<Utc>,
    ) -> Result<ApiResponse, HttpError> {
        let id = request
            .headers
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case("idempotency-key"))
            .map(|(_, key)| key.clone())
            .ok_or(HttpError::BadRequest)?;
        let preview = self.preview(store, kind, &id, &request, now).await?;
        let op = Operation {
            id,
            request,
            label: preview.label,
            state: "pending".into(),
            message: None,
            attempts: 0,
        };
        if store.enqueue(&op).await.map_err(cache)? {
            for (path, body) in preview.changes {
                let at = store
                    .response(&path)
                    .await
                    .map_err(cache)?
                    .map_or(now, |(_, at)| at);
                // A timer's time is counted from when its state was set.
                let at = if path == CURRENT { now } else { at };
                store
                    .save_response(&path, &body.to_string(), at)
                    .await
                    .map_err(cache)?;
            }
            self.changed();
        }
        Ok(answer(
            preview.status,
            &preview.body,
            Some("x-momentum-queued"),
        ))
    }

    async fn documents(&self, store: &Store) -> Result<Vec<(String, Value)>, HttpError> {
        let mut all = Vec::new();
        for path in store.paths().await.map_err(cache)? {
            if let Some((body, _)) = store.response(&path).await.map_err(cache)?
                && let Ok(value) = serde_json::from_str(&body)
            {
                all.push((path, value));
            }
        }
        Ok(all)
    }

    /// Fails with `Offline` when too little is kept here to show the change,
    /// which also means the screen that asked for it could not be open.
    async fn preview(
        &self,
        store: &Store,
        kind: &Kind,
        id: &str,
        request: &ApiRequest,
        now: DateTime<Utc>,
    ) -> Result<Preview, HttpError> {
        let body = body_of(request);
        let documents = self.documents(store).await?;
        match kind {
            Kind::Entry => {
                let amount = body["amount"].as_str().and_then(|a| a.parse().ok());
                let (Some(metric), Some(entry), Some(amount)) =
                    (body["metric_id"].as_str(), body["kind"].as_str(), amount)
                else {
                    return Err(HttpError::BadRequest);
                };
                let moved = move_measure(documents, metric, entry, amount, &body["on"]);
                let journey = moved.journey.ok_or(HttpError::Offline)?;
                let sign = if entry == "add" { "+" } else { "Total " };
                let unit = unit_of(&journey, metric);
                let label = format!("{sign}{amount} {unit} · {}", name_of(&journey));
                let day = body["on"]
                    .as_str()
                    .or(journey["today"]["date"].as_str())
                    .unwrap_or_default()
                    .to_owned();
                let event = json!({
                    "id": body["id"], "metric_id": metric, "kind": entry,
                    "amount": body["amount"],
                    "occurred_at": body["occurred_at"].as_str().map_or_else(|| stamp(now), Into::into),
                    "local_date": day, "note": body["note"].as_str().unwrap_or_default(),
                    "voided": null, "value_after": moved.total,
                });
                Ok(Preview {
                    status: 201,
                    body: json!({ "event": event, "journey": journey }),
                    changes: moved.changes,
                    label,
                })
            }
            // Only an entry that has not been sent can be taken back here.
            Kind::Undo(event) => {
                let queue = store.queue().await.map_err(cache)?;
                let added = queue
                    .iter()
                    .map(|op| body_of(&op.request))
                    .find(|b| b["id"] == event.as_str() && b["kind"] == "add")
                    .ok_or(HttpError::Offline)?;
                let amount: Decimal = added["amount"]
                    .as_str()
                    .and_then(|a| a.parse().ok())
                    .ok_or(HttpError::Offline)?;
                let metric = added["metric_id"].as_str().ok_or(HttpError::Offline)?;
                let moved = move_measure(documents, metric, "add", -amount, &added["on"]);
                let journey = moved.journey.ok_or(HttpError::Offline)?;
                Ok(Preview {
                    status: 200,
                    label: format!("Undo · {}", name_of(&journey)),
                    body: journey,
                    changes: moved.changes,
                })
            }
            Kind::Task(task) => {
                let done = body["done"].as_bool().unwrap_or(true);
                let today = chrono::Local::now().date_naive().to_string();
                let mut changes = Vec::new();
                let mut found = None;
                for (path, mut value) in documents {
                    if path.ends_with("/tasks")
                        && let Some(title) = preview::apply_task(&mut value, task, done, &today)
                    {
                        found = Some((title, value.clone()));
                        changes.push((path, value));
                    }
                }
                let (title, list) = found.ok_or(HttpError::Offline)?;
                let what = if done { "Done" } else { "Not done" };
                Ok(Preview {
                    status: 200,
                    body: list,
                    changes,
                    label: format!("{what}: {title}"),
                })
            }
            Kind::Journal => {
                let journey = body["journey_id"].as_str();
                let name = documents
                    .iter()
                    .find(|(path, _)| path == "/api/v1/journeys")
                    .and_then(|(_, list)| list["items"].as_array())
                    .and_then(|items| items.iter().find(|j| j["id"].as_str() == journey))
                    .map(|j| j["name"].clone());
                let mut entry = body.clone();
                if let Some(map) = entry.as_object_mut() {
                    map.remove("at");
                }
                entry["id"] = id.into();
                entry["journey_name"] = name.unwrap_or(Value::Null);
                entry["occurred_at"] = body["at"].clone();
                entry["local_date"] = chrono::Local::now().date_naive().to_string().into();
                entry["revision"] = 0.into();
                entry["files"] = json!([]);
                let mut changes = Vec::new();
                for (path, mut value) in documents {
                    let listed = path.starts_with("/api/v1/journal?")
                        && (!path.contains("journey_id=")
                            || journey.is_some_and(|j| path.contains(j)));
                    if listed && let Some(items) = value["items"].as_array_mut() {
                        items.insert(0, entry.clone());
                        changes.push((path, value));
                    }
                }
                Ok(Preview {
                    status: 201,
                    body: entry,
                    changes,
                    label: "Journal entry".into(),
                })
            }
            Kind::Focus(session_id, action) => {
                let (kept, saved_at) = store
                    .response(CURRENT)
                    .await
                    .map_err(cache)?
                    .ok_or(HttpError::Offline)?;
                let mut current: Value =
                    serde_json::from_str(&kept).map_err(|_| HttpError::Offline)?;
                let mut session = current["session"].take();
                if session["id"].as_str() != Some(session_id) {
                    return Err(HttpError::Offline);
                }
                if session["state"] == "running" {
                    let elapsed = session["elapsed_s"].as_i64().unwrap_or(0);
                    let ran = elapsed + (now - saved_at).num_seconds();
                    let limit = session["planned_s"].as_i64().unwrap_or(i64::MAX);
                    session["elapsed_s"] = ran.min(limit).into();
                }
                session["state"] = match action.as_str() {
                    "pause" => "paused",
                    "resume" => "running",
                    _ => "finished",
                }
                .into();
                let kept = if action == "stop" {
                    session["ended_at"] = stamp(now).into();
                    json!({ "session": null })
                } else {
                    json!({ "session": session })
                };
                Ok(Preview {
                    status: 200,
                    body: session,
                    changes: vec![(CURRENT.into(), kept)],
                    label: format!("{} the focus timer", capital(action)),
                })
            }
        }
    }

    async fn local(&self, store: &Store) -> Result<Option<LocalSession>, HttpError> {
        let kept = store.note("timer").await.map_err(cache)?;
        Ok(kept.and_then(|text| serde_json::from_str(&text).ok()))
    }

    async fn keep(&self, store: &Store, session: Option<&LocalSession>) -> Result<(), HttpError> {
        let text = session.and_then(|s| serde_json::to_string(s).ok());
        store
            .set_note("timer", text.as_deref())
            .await
            .map_err(cache)?;
        self.changed();
        Ok(())
    }

    async fn start_timer(
        &self,
        remote: &impl Remote,
        store: &Store,
        request: ApiRequest,
    ) -> Result<ApiResponse, HttpError> {
        if self.local(store).await?.is_some() {
            let problem = json!({
                "status": 409, "code": "focus_running",
                "title": "A focus session is already running."
            });
            return Ok(answer(409, &problem, None));
        }
        if self.online() {
            match self.must_reach(remote, request.clone()).await {
                Err(HttpError::Offline) => {}
                other => return other,
            }
        }
        let body = body_of(&request);
        let journey = body["journey_id"].as_str().map(str::to_owned);
        let documents = self.documents(store).await?;
        let journey_name = documents
            .iter()
            .find(|(path, _)| path == "/api/v1/journeys")
            .and_then(|(_, list)| list["items"].as_array())
            .and_then(|items| {
                items
                    .iter()
                    .find(|j| j["id"].as_str() == journey.as_deref())
            })
            .and_then(|j| j["name"].as_str().map(str::to_owned));
        let session = LocalSession {
            id: uuid::Uuid::now_v7().to_string(),
            journey_id: journey,
            journey_name,
            task_id: body["task_id"].as_str().map(str::to_owned),
            mode: body["mode"].as_str().unwrap_or("stopwatch").into(),
            planned_minutes: body["planned_minutes"].as_i64(),
            started_at: Utc::now(),
            paused_at: None,
            paused_s: 0,
        };
        self.keep(store, Some(&session)).await?;
        let view = session.view(Utc::now(), None, "");
        Ok(answer(201, &view, Some("x-momentum-queued")))
    }

    async fn local_timer(
        &self,
        remote: &impl Remote,
        store: &Store,
        mut session: LocalSession,
        action: &str,
        request: &ApiRequest,
    ) -> Result<ApiResponse, HttpError> {
        let now = Utc::now();
        if action != "stop" {
            if action == "pause" {
                session.pause(now);
            } else {
                session.resume(now);
            }
            self.keep(store, Some(&session)).await?;
            return Ok(answer(200, &session.view(now, None, ""), None));
        }
        let note = body_of(request)["note"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        let name = session.journey_name.clone();
        let (view, record) = session.finish(now, &note);
        let minutes = view["elapsed_s"].as_i64().unwrap_or(0) / 60;
        let key = uuid::Uuid::now_v7().to_string();
        let op = Operation {
            id: key.clone(),
            request: ApiRequest {
                method: "POST".into(),
                path: format!("{SESSIONS}/record"),
                headers: BTreeMap::from([
                    ("content-type".into(), "application/json".into()),
                    ("idempotency-key".into(), key),
                ]),
                body: Some(record.to_string()),
            },
            label: match name {
                Some(name) => format!("Focus {minutes} m · {name}"),
                None => format!("Focus {minutes} m"),
            },
            state: "pending".into(),
            message: None,
            attempts: 0,
        };
        store.enqueue(&op).await.map_err(cache)?;
        self.keep(store, None).await?;
        if self.online() {
            self.send_queue(remote, store).await?;
        }
        Ok(answer(200, &view, Some("x-momentum-queued")))
    }

    /// Sends what is waiting, oldest first. Says whether anything was accepted.
    async fn send_queue(&self, remote: &impl Remote, store: &Store) -> Result<bool, HttpError> {
        let _one = self.sending.lock().await;
        let mut accepted = false;
        for mut op in store.queue().await.map_err(cache)? {
            if op.state != "pending" {
                continue;
            }
            let response = match remote.send(op.request.clone()).await {
                Ok(response) => response,
                Err(error) if lost(&error) => {
                    self.set_online(false);
                    break;
                }
                Err(error) => return Err(error),
            };
            match response.status {
                200..=299 => {
                    store.remove(&op.id).await.map_err(cache)?;
                    accepted = true;
                    self.changed();
                }
                status if away(status) => {
                    self.set_online(false);
                    break;
                }
                // Too many at once: later.
                429 => break,
                status => {
                    let problem: Value =
                        serde_json::from_str(&response.body).unwrap_or(Value::Null);
                    op.message = problem["errors"][0]["message"]
                        .as_str()
                        .or(problem["title"].as_str())
                        .map(str::to_owned);
                    op.attempts += 1;
                    if status == 409 && problem["code"] == "stale_revision" {
                        op.state = "conflict".into();
                    } else if status < 500 || op.attempts >= ATTEMPTS {
                        op.state = "failed".into();
                    }
                    store.update(&op).await.map_err(cache)?;
                    self.changed();
                    // A server error may pass: keep the order and try later.
                    if op.state == "pending" {
                        break;
                    }
                }
            }
        }
        Ok(accepted)
    }

    /// Run now and then: sends what waits, and fetches what changed elsewhere.
    pub async fn tick(&self, remote: &impl Remote, config: &ServerConfig) -> Result<(), HttpError> {
        let Some(store) = self.store(config).await? else {
            return Ok(());
        };
        let accepted = self.send_queue(remote, &store).await?;
        let response = match remote.send(get("/api/v1/sync/cursor")).await {
            Ok(response) if away(response.status) => {
                self.set_online(false);
                return Ok(());
            }
            Ok(response) => response,
            Err(error) if lost(&error) => {
                self.set_online(false);
                return Ok(());
            }
            Err(error) => return Err(error),
        };
        self.set_online(true);
        if response.status != 200 {
            return Ok(());
        }
        let cursor = serde_json::from_str::<Value>(&response.body)
            .ok()
            .and_then(|body| body["cursor"].as_i64())
            .map(|c| c.to_string());
        let seen = store.note("cursor").await.map_err(cache)?;
        // Fetching now would hide changes that have not been sent.
        if (accepted || cursor != seen)
            && !self.pending(&store).await?
            && self.refresh(remote, &store).await?
        {
            store
                .set_note("cursor", cursor.as_deref())
                .await
                .map_err(cache)?;
            self.changed();
        }
        Ok(())
    }

    /// Reads again everything kept, and what should be. Says whether it finished.
    async fn refresh(&self, remote: &impl Remote, store: &Store) -> Result<bool, HttpError> {
        let mut paths: Vec<String> = AHEAD.iter().map(|p| (*p).into()).collect();
        if let Ok(response) = remote.send(get("/api/v1/journeys")).await
            && let Ok(list) = serde_json::from_str::<Value>(&response.body)
        {
            for id in list["items"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|j| j["id"].as_str())
            {
                let journey = format!("/api/v1/journeys/{id}");
                for part in [
                    "",
                    "/tasks",
                    "/milestones",
                    "/forecast",
                    "/history?limit=20",
                ] {
                    paths.push(format!("{journey}{part}"));
                }
            }
        }
        paths.extend(store.paths().await.map_err(cache)?);
        let mut seen = BTreeSet::new();
        // Pictures never change once uploaded.
        paths.retain(|p| !p.starts_with("/api/v1/files/") && seen.insert(p.clone()));
        for path in paths.into_iter().take(MOST_REFRESHED) {
            match remote.send(get(&path)).await {
                Ok(response) if response.status == 200 => store
                    .save_response(&path, &response.body, Utc::now())
                    .await
                    .map_err(cache)?,
                Ok(response) if response.status == 404 => {
                    store.forget_response(&path).await.map_err(cache)?;
                }
                Ok(response) if away(response.status) => return Ok(false),
                Ok(_) => {}
                Err(error) if lost(&error) => return Ok(false),
                Err(error) => return Err(error),
            }
        }
        Ok(true)
    }

    pub async fn status(&self, config: &ServerConfig) -> Result<SyncStatus, HttpError> {
        let queue = match self.store(config).await? {
            Some(store) => store.queue().await.map_err(cache)?,
            None => Vec::new(),
        };
        Ok(SyncStatus {
            online: self.online(),
            waiting: queue
                .into_iter()
                .map(|op| Waiting {
                    id: op.id,
                    label: op.label,
                    state: op.state,
                    message: op.message,
                })
                .collect(),
            version: self.version.load(Ordering::SeqCst),
        })
    }

    /// What the user decided about a change the server did not accept:
    /// `retry`, `discard`, or `overwrite` to keep this device's total.
    pub async fn resolve(
        &self,
        remote: &impl Remote,
        config: &ServerConfig,
        id: &str,
        action: &str,
    ) -> Result<(), HttpError> {
        let Some(store) = self.store(config).await? else {
            return Ok(());
        };
        let Some(mut op) = store.find(id).await.map_err(cache)? else {
            return Ok(());
        };
        match action {
            "discard" => {
                store.remove(id).await.map_err(cache)?;
                // What it showed must be read again.
                store.set_note("cursor", None).await.map_err(cache)?;
            }
            "retry" | "overwrite" => {
                if action == "overwrite" {
                    let mut body = body_of(&op.request);
                    let response = self.must_reach(remote, get("/api/v1/journeys")).await?;
                    let mut list: Value =
                        serde_json::from_str(&response.body).map_err(|_| HttpError::NotMomentum)?;
                    let metric = body["metric_id"].as_str().unwrap_or_default().to_owned();
                    let revision = revision_of(&mut list, &metric).ok_or(HttpError::Offline)?;
                    body["base_revision"] = revision.into();
                    op.request.body = Some(body.to_string());
                }
                op.state = "pending".into();
                op.message = None;
                op.attempts = 0;
                store.update(&op).await.map_err(cache)?;
            }
            _ => return Err(HttpError::BadRequest),
        }
        self.changed();
        self.tick(remote, config).await
    }

    /// Signing out removes what was read. What was not yet sent stays for the
    /// next time this account signs in here.
    pub async fn forget(&self, config: &ServerConfig) -> Result<(), HttpError> {
        if let Some(store) = self.store(config).await? {
            store.forget_responses().await.map_err(cache)?;
        }
        Ok(())
    }

    pub async fn keep_user(&self, config: &ServerConfig, user: &Value) -> Result<(), HttpError> {
        if let Some(store) = self.store(config).await? {
            store
                .save_response("/api/v1/me", &user.to_string(), Utc::now())
                .await
                .map_err(cache)?;
        }
        Ok(())
    }

    /// Who was signed in, for starting up without the server.
    pub async fn kept_user(&self, config: &ServerConfig) -> Result<Option<Value>, HttpError> {
        let Some(store) = self.store(config).await? else {
            return Ok(None);
        };
        let kept = store.response("/api/v1/me").await.map_err(cache)?;
        Ok(kept.and_then(|(body, _)| serde_json::from_str(&body).ok()))
    }
}

struct Preview {
    status: u16,
    body: Value,
    /// Kept answers as they should now read.
    changes: Vec<(String, Value)>,
    label: String,
}

struct Moved {
    journey: Option<Value>,
    total: Option<String>,
    changes: Vec<(String, Value)>,
}

/// Applies an amount to a measure in every kept answer that shows it.
fn move_measure(
    documents: Vec<(String, Value)>,
    metric: &str,
    kind: &str,
    amount: Decimal,
    on: &Value,
) -> Moved {
    let mut moved = Moved {
        journey: None,
        total: None,
        changes: Vec::new(),
    };
    for (path, mut value) in documents {
        let mut touched = false;
        preview::each_journey(&mut value, &mut |journey| {
            let today = on.is_null() || *on == journey["today"]["date"];
            if let Some(total) = preview::apply_entry(journey, metric, kind, amount, today) {
                touched = true;
                // The journey's own page knows the most about it.
                let own = path.starts_with("/api/v1/journeys/");
                if moved.journey.is_none() || own {
                    moved.journey = Some(journey.clone());
                    moved.total = Some(total);
                }
            }
        });
        if touched {
            moved.changes.push((path, value));
        }
    }
    moved
}

fn name_of(journey: &Value) -> &str {
    journey["name"].as_str().unwrap_or("Journey")
}

fn unit_of<'a>(journey: &'a Value, metric: &str) -> &'a str {
    std::iter::once(&journey["metric"])
        .chain(journey["other_metrics"].as_array().into_iter().flatten())
        .find(|m| m["id"] == metric)
        .and_then(|m| m["unit_label"].as_str())
        .unwrap_or_default()
}

fn revision_of(list: &mut Value, metric: &str) -> Option<i64> {
    let mut found = None;
    preview::each_journey(list, &mut |journey| {
        let measures = std::iter::once(&journey["metric"])
            .chain(journey["other_metrics"].as_array().into_iter().flatten());
        for m in measures {
            if m["id"] == metric {
                found = m["revision"].as_i64();
            }
        }
    });
    found
}

fn capital(word: &str) -> String {
    let mut letters = word.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

#[cfg(test)]
mod tests;
