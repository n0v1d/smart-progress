#![allow(clippy::unwrap_used)]

use std::sync::Mutex as Sync;

use super::*;

/// A server that answers from a table and can be switched off.
#[derive(Default)]
struct Fake {
    off: AtomicBool,
    /// Answers writes with a stale total, once set.
    stale: AtomicBool,
    writes: Sync<Vec<ApiRequest>>,
}

const JOURNEY: &str = "/api/v1/journeys/j";

fn journey(current: &str, revision: i64) -> Value {
    json!({
        "id": "j", "name": "Book", "other_metrics": [],
        "metric": { "id": "m", "unit_label": "pages", "current": current, "target_value": "200",
                    "percent": 50, "remaining": "100", "revision": revision },
        "today": { "date": "2026-12-28", "credit": "0", "status": "not_scheduled" }
    })
}

impl Remote for Fake {
    async fn send(&self, request: ApiRequest) -> Result<ApiResponse, HttpError> {
        if self.off.load(Ordering::SeqCst) {
            return Err(HttpError::Unreachable("off".into()));
        }
        if request.method != "GET" {
            self.writes.lock().unwrap().push(request.clone());
            if self.stale.load(Ordering::SeqCst) && body_of(&request)["base_revision"] == 3 {
                let problem = json!({ "code": "stale_revision", "title": "Changed elsewhere." });
                return Ok(answer(409, &problem, None));
            }
            return Ok(answer(201, &json!({}), None));
        }
        let body = match request.path.as_str() {
            JOURNEY => journey("100", 3),
            "/api/v1/journeys" => json!({ "items": [journey("100", 9)] }),
            CURRENT => json!({ "session": null }),
            "/api/v1/journal?limit=30" => json!({ "items": [], "more": false }),
            "/api/v1/sync/cursor" => json!({ "cursor": 1 }),
            _ => return Ok(answer(404, &Value::Null, None)),
        };
        Ok(answer(200, &body, None))
    }
}

struct Setup {
    offline: Offline,
    server: Fake,
    config: ServerConfig,
    directory: PathBuf,
}

impl Drop for Setup {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.directory);
    }
}

impl Setup {
    fn new() -> Self {
        let directory = std::env::temp_dir().join(format!("momentum-{}", uuid::Uuid::now_v7()));
        Self {
            offline: Offline::new(directory.clone()),
            server: Fake::default(),
            config: ServerConfig {
                url: "https://momentum.example.com".into(),
                instance_id: "one".into(),
                allow_insecure: false,
                device_id: None,
                user_id: Some("u".into()),
            },
            directory,
        }
    }

    async fn send(&self, method: &str, path: &str, body: Value) -> (u16, Value) {
        let request = ApiRequest {
            method: method.into(),
            path: path.into(),
            headers: BTreeMap::from([("idempotency-key".into(), uuid::Uuid::now_v7().to_string())]),
            body: (!body.is_null()).then(|| body.to_string()),
        };
        let response = self
            .offline
            .handle(&self.server, &self.config, request)
            .await
            .unwrap();
        let body = serde_json::from_str(&response.body).unwrap_or(Value::Null);
        (response.status, body)
    }

    async fn read(&self, path: &str) -> Value {
        let (status, body) = self.send("GET", path, Value::Null).await;
        assert_eq!(status, 200, "{path}");
        body
    }

    fn switch(&self, off: bool) {
        self.server.off.store(off, Ordering::SeqCst);
    }

    async fn status(&self) -> SyncStatus {
        self.offline.status(&self.config).await.unwrap()
    }

    fn sent(&self) -> Vec<ApiRequest> {
        self.server.writes.lock().unwrap().clone()
    }
}

fn entry(id: &str, kind: &str, amount: &str) -> Value {
    json!({ "id": id, "metric_id": "m", "kind": kind, "amount": amount, "note": "",
            "base_revision": if kind == "add" { Value::Null } else { json!(3) } })
}

#[tokio::test]
async fn progress_logged_offline_is_shown_kept_and_sent_once_in_order() {
    let app = Setup::new();
    app.read(JOURNEY).await;
    app.switch(true);
    assert_eq!(app.read(JOURNEY).await["metric"]["current"], "100");
    assert!(!app.status().await.online);

    let (status, logged) = app
        .send("POST", "/api/v1/progress-events", entry("e1", "add", "5"))
        .await;
    assert_eq!(status, 201);
    assert_eq!(logged["journey"]["metric"]["current"], "105");
    assert_eq!(logged["event"]["value_after"], "105");
    app.send("POST", "/api/v1/progress-events", entry("e2", "add", "2"))
        .await;
    assert_eq!(app.read(JOURNEY).await["metric"]["current"], "107");
    let waiting = app.status().await.waiting;
    assert_eq!(waiting.len(), 2);
    assert_eq!(waiting[0].label, "+5 pages · Book");

    // Taking one back, before it was sent, takes it off the screen too.
    let (_, after) = app
        .send("POST", "/api/v1/progress-events/e2/void", Value::Null)
        .await;
    assert_eq!(after["metric"]["current"], "105");

    app.switch(false);
    app.offline.tick(&app.server, &app.config).await.unwrap();
    let paths: Vec<_> = app.sent().iter().map(|r| r.path.clone()).collect();
    assert_eq!(
        paths,
        [
            "/api/v1/progress-events",
            "/api/v1/progress-events",
            "/api/v1/progress-events/e2/void"
        ]
    );
    assert!(
        body_of(&app.sent()[0])["occurred_at"].is_string(),
        "dated when made"
    );
    assert!(app.status().await.waiting.is_empty());
    // Sending again does nothing: the queue is empty.
    app.offline.tick(&app.server, &app.config).await.unwrap();
    assert_eq!(app.sent().len(), 3);
}

#[tokio::test]
async fn a_total_changed_elsewhere_waits_for_a_decision() {
    let app = Setup::new();
    app.read(JOURNEY).await;
    app.switch(true);
    app.send("POST", "/api/v1/progress-events", entry("e1", "set", "120"))
        .await;
    app.switch(false);
    app.server.stale.store(true, Ordering::SeqCst);
    app.offline.tick(&app.server, &app.config).await.unwrap();
    let waiting = app.status().await.waiting;
    assert_eq!(waiting[0].state, "conflict");
    assert_eq!(waiting[0].message.as_deref(), Some("Changed elsewhere."));

    let id = waiting[0].id.clone();
    app.offline
        .resolve(&app.server, &app.config, &id, "overwrite")
        .await
        .unwrap();
    assert!(app.status().await.waiting.is_empty());
    assert_eq!(body_of(app.sent().last().unwrap())["base_revision"], 9);
}

#[tokio::test]
async fn a_timer_and_a_journal_entry_work_without_the_server() {
    let app = Setup::new();
    app.read(CURRENT).await;
    app.read("/api/v1/journal?limit=30").await;
    app.switch(true);
    app.read(CURRENT).await;

    let start = json!({ "journey_id": null, "task_id": null, "mode": "stopwatch",
                        "planned_minutes": null });
    let (status, session) = app.send("POST", SESSIONS, start.clone()).await;
    assert_eq!((status, &session["state"]), (201, &json!("running")));
    assert_eq!(app.send("POST", SESSIONS, start).await.0, 409);
    assert_eq!(app.read(CURRENT).await["session"]["id"], session["id"]);
    let act = |action: &str| format!("{SESSIONS}/{}/{action}", session["id"].as_str().unwrap());
    assert_eq!(
        app.send("POST", &act("pause"), Value::Null).await.1["state"],
        "paused"
    );
    assert_eq!(
        app.send("POST", &act("resume"), Value::Null).await.1["state"],
        "running"
    );
    let (_, done) = app
        .send("POST", &act("stop"), json!({ "note": "Train" }))
        .await;
    assert_eq!(done["state"], "finished");
    assert!(app.read(CURRENT).await["session"].is_null());

    let note = json!({ "journey_id": null, "body": "Offline thought" });
    let (status, _) = app.send("POST", "/api/v1/journal", note).await;
    assert_eq!(status, 201);
    let listed = app.read("/api/v1/journal?limit=30").await;
    assert_eq!(listed["items"][0]["body"], "Offline thought");

    app.switch(false);
    app.offline.tick(&app.server, &app.config).await.unwrap();
    let paths: Vec<_> = app.sent().iter().map(|r| r.path.clone()).collect();
    assert_eq!(paths, ["/api/v1/focus-sessions/record", "/api/v1/journal"]);
    assert_eq!(body_of(&app.sent()[0])["note"], "Train");
}

#[tokio::test]
async fn other_changes_need_the_server_and_signing_out_keeps_the_queue() {
    let app = Setup::new();
    app.read(JOURNEY).await;
    app.switch(true);
    let request = ApiRequest {
        method: "DELETE".into(),
        path: JOURNEY.into(),
        ..ApiRequest::default()
    };
    let refused = app.offline.handle(&app.server, &app.config, request).await;
    assert!(matches!(refused, Err(HttpError::Offline)));

    app.send("POST", "/api/v1/progress-events", entry("e1", "add", "1"))
        .await;
    app.offline.forget(&app.config).await.unwrap();
    assert_eq!(app.status().await.waiting.len(), 1);
    let gone = app
        .offline
        .handle(&app.server, &app.config, get(JOURNEY))
        .await;
    assert!(matches!(gone, Err(HttpError::Offline)));
}

/// The real server, reached through a switch.
struct Switched<'a> {
    live: Live<'a>,
    off: &'a AtomicBool,
}

impl Remote for Switched<'_> {
    async fn send(&self, request: ApiRequest) -> Result<ApiResponse, HttpError> {
        if self.off.load(Ordering::SeqCst) {
            return Err(HttpError::Unreachable("off".into()));
        }
        self.live.send(request).await
    }
}

#[derive(Default)]
struct Memory(Sync<BTreeMap<String, String>>);

impl crate::session::SecretStore for Memory {
    fn get(&self, account: &str) -> Result<Option<String>, String> {
        Ok(self.0.lock().unwrap().get(account).cloned())
    }
    fn set(&self, account: &str, secret: &str) -> Result<(), String> {
        self.0.lock().unwrap().insert(account.into(), secret.into());
        Ok(())
    }
    fn delete(&self, account: &str) -> Result<(), String> {
        self.0.lock().unwrap().remove(account);
        Ok(())
    }
}

/// Offline and back against a running server, to check that the previews fit
/// what the server really sends. It adds a journey to the account it is given.
///
/// `MOMENTUM_E2E_URL`, `MOMENTUM_E2E_EMAIL` and `MOMENTUM_E2E_PASSWORD`.
#[tokio::test]
#[ignore = "needs a running server and an account on it"]
async fn offline_work_reaches_a_real_server() {
    let var = |name: &str| std::env::var(name).unwrap();
    let app = Setup::new();
    let api = Api::new().unwrap();
    let url = var("MOMENTUM_E2E_URL");
    let meta = api.meta(&url::Url::parse(&url).unwrap()).await.unwrap();
    let mut config = ServerConfig {
        url,
        instance_id: meta.instance_id,
        allow_insecure: true,
        device_id: None,
        user_id: None,
    };
    let session = Session::new(Arc::new(Memory::default()));
    let body = json!({
        "email": var("MOMENTUM_E2E_EMAIL"), "password": var("MOMENTUM_E2E_PASSWORD"),
        "device": { "name": "offline test", "platform": "macos", "app_version": "0.1.0" }
    });
    let signed_in = session
        .open(&api, &config, "/api/v1/auth/login", body)
        .await
        .unwrap();
    config.user_id = signed_in.user["id"].as_str().map(str::to_owned);

    let off = AtomicBool::new(false);
    let remote = Switched {
        live: Live {
            api: &api,
            session: &session,
            config: &config,
        },
        off: &off,
    };
    let call = async |method: &str, path: &str, body: Value| {
        let request = ApiRequest {
            method: method.into(),
            path: path.into(),
            headers: BTreeMap::from([
                ("content-type".into(), "application/json".into()),
                ("idempotency-key".into(), uuid::Uuid::now_v7().to_string()),
            ]),
            body: (!body.is_null()).then(|| body.to_string()),
        };
        let response = app.offline.handle(&remote, &config, request).await.unwrap();
        let body: Value = serde_json::from_str(&response.body).unwrap_or(Value::Null);
        assert!(response.status < 300, "{path}: {} {body}", response.status);
        body
    };

    let journey = call(
        "POST",
        "/api/v1/journeys",
        json!({ "method": "pages", "status": "active",
                "details": { "name": "Offline check", "icon": "book", "accent": "teal",
                    "priority": "normal", "unit_label": "pages", "start_value": "0",
                    "target_value": "100" } }),
    )
    .await;
    let id = journey["id"].as_str().unwrap().to_owned();
    let metric = journey["metric"]["id"].as_str().unwrap().to_owned();
    let page = format!("/api/v1/journeys/{id}");
    let task = call(
        "POST",
        &format!("{page}/tasks"),
        json!({ "task": { "title": "Chapter one", "priority": "normal", "weight": 1 } }),
    )
    .await;
    let task_id = task["items"][0]["id"].as_str().unwrap().to_owned();
    app.offline.tick(&remote, &config).await.unwrap();

    off.store(true, Ordering::SeqCst);
    let progress = |kind: &str, amount: &str, base: Value| {
        json!({ "id": uuid::Uuid::now_v7(), "metric_id": metric, "kind": kind,
                "amount": amount, "note": "", "base_revision": base })
    };
    let logged = call(
        "POST",
        "/api/v1/progress-events",
        progress("add", "7", Value::Null),
    )
    .await;
    assert_eq!(logged["journey"]["metric"]["current"], "7");
    let revision = logged["journey"]["metric"]["revision"].clone();
    call(
        "POST",
        "/api/v1/progress-events",
        progress("set", "20", revision),
    )
    .await;
    assert_eq!(
        call("GET", &page, Value::Null).await["metric"]["current"],
        "20"
    );
    let ticked = call(
        "POST",
        &format!("/api/v1/tasks/{task_id}/completion"),
        json!({ "done": true }),
    )
    .await;
    assert_eq!(ticked["items"][0]["done"], true);
    let started = call(
        "POST",
        SESSIONS,
        json!({ "journey_id": id, "task_id": null, "mode": "stopwatch",
                "planned_minutes": null }),
    )
    .await;
    let stop = format!("{SESSIONS}/{}/stop", started["id"].as_str().unwrap());
    call("POST", &stop, json!({ "note": "Offline" })).await;
    call(
        "POST",
        "/api/v1/journal",
        json!({ "journey_id": id, "completed": "", "learned": "", "problems": "",
                "solutions": "", "body": "Written offline", "next_action": "",
                "confidence": null, "minutes": null }),
    )
    .await;
    assert_eq!(app.offline.status(&config).await.unwrap().waiting.len(), 5);

    off.store(false, Ordering::SeqCst);
    app.offline.tick(&remote, &config).await.unwrap();
    let left = app.offline.status(&config).await.unwrap().waiting;
    assert!(left.is_empty(), "{left:?}");
    let after = call("GET", &page, Value::Null).await;
    assert_eq!(after["metric"]["current"], "20", "once, and in order");
    let tasks = call("GET", &format!("{page}/tasks"), Value::Null).await;
    assert_eq!(tasks["items"][0]["done"], true);
    let journal = call(
        "GET",
        &format!("/api/v1/journal?journey_id={id}"),
        Value::Null,
    )
    .await;
    assert_eq!(journal["items"][0]["body"], "Written offline");
    call("DELETE", &page, Value::Null).await;
    session.sign_out(&api, &config).await.unwrap();
}
