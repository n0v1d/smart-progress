use std::{
    collections::HashMap,
    sync::{Mutex as StdMutex, PoisonError},
};

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

use super::*;

#[derive(Default)]
struct MemoryStore(StdMutex<HashMap<String, String>>);

impl MemoryStore {
    fn values(&self) -> Vec<String> {
        let map = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        map.values().cloned().collect()
    }
}

impl SecretStore for MemoryStore {
    fn get(&self, account: &str) -> Result<Option<String>, String> {
        let map = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(map.get(account).cloned())
    }
    fn set(&self, account: &str, secret: &str) -> Result<(), String> {
        let mut map = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        map.insert(account.into(), secret.into());
        Ok(())
    }
    fn delete(&self, account: &str) -> Result<(), String> {
        let mut map = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        map.remove(account);
        Ok(())
    }
}

/// A pretend Momentum server. Only the newest access and refresh tokens work.
#[derive(Default)]
struct Fake {
    generation: u32,
    revoked: bool,
    /// Every request line the server saw.
    seen: Vec<String>,
}

impl Fake {
    fn answer(&mut self, line: &str, head: &str, body: &str) -> (u16, String) {
        self.seen.push(line.to_owned());
        let signed_in = |generation: u32| {
            (
                200,
                format!(
                    r#"{{"access_token":"access-{generation}","expires_in":900,"refresh_token":"refresh-{generation}","device_id":"device-1","user":{{"email":"a@b.c"}}}}"#
                ),
            )
        };
        let refused = (
            401,
            r#"{"code":"not_signed_in","title":"Sign in again"}"#.into(),
        );
        if line.starts_with("GET /api/v1/meta") {
            return (200, r#"{"service":"momentum","instance_id":"one","server_version":"0.1.0","api_version":1,"min_client_version":"0.1.0"}"#.into());
        }
        if line.starts_with("POST /api/v1/auth/login") {
            if !body.contains("right") {
                return (
                    401,
                    r#"{"code":"invalid_credentials","title":"Wrong email or password"}"#.into(),
                );
            }
            self.generation = 1;
            return signed_in(1);
        }
        if line.starts_with("POST /api/v1/auth/refresh") {
            if self.revoked || !body.contains(&format!("refresh-{}\"", self.generation)) {
                return refused;
            }
            self.generation += 1;
            return signed_in(self.generation);
        }
        let current = format!("authorization: bearer access-{}\r", self.generation);
        if self.revoked || !head.to_ascii_lowercase().contains(&current) {
            return refused;
        }
        (200, r#"{"email":"a@b.c"}"#.into())
    }
}

async fn fake_server() -> (ServerConfig, Arc<StdMutex<Fake>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let fake = Arc::new(StdMutex::new(Fake::default()));
    let shared = Arc::clone(&fake);
    tokio::spawn(async move {
        loop {
            let (mut stream, _) = listener.accept().await.unwrap();
            let shared = Arc::clone(&shared);
            tokio::spawn(async move {
                let mut received = Vec::new();
                let mut chunk = [0u8; 4096];
                loop {
                    let count = stream.read(&mut chunk).await.unwrap();
                    received.extend_from_slice(&chunk[..count]);
                    let text = String::from_utf8_lossy(&received).into_owned();
                    let Some((head, body)) = text.split_once("\r\n\r\n") else {
                        continue;
                    };
                    let length = head
                        .to_ascii_lowercase()
                        .lines()
                        .find_map(|l| l.strip_prefix("content-length:")?.trim().parse().ok())
                        .unwrap_or(0usize);
                    if body.len() < length && count > 0 {
                        continue;
                    }
                    let line = head.lines().next().unwrap_or_default();
                    let (status, reply) =
                        shared
                            .lock()
                            .unwrap()
                            .answer(line, &format!("{head}\r"), body);
                    let response = format!(
                        "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{reply}",
                        reply.len()
                    );
                    stream.write_all(response.as_bytes()).await.unwrap();
                    return;
                }
            });
        }
    });
    let config = ServerConfig {
        url: format!("http://{address}"),
        instance_id: "one".into(),
        allow_insecure: false,
        device_id: None,
        user_id: None,
    };
    (config, fake)
}

struct Harness {
    api: Api,
    store: Arc<MemoryStore>,
    config: ServerConfig,
    fake: Arc<StdMutex<Fake>>,
}

impl Harness {
    async fn new() -> Self {
        let (config, fake) = fake_server().await;
        Self {
            api: Api::new().unwrap(),
            store: Arc::default(),
            config,
            fake,
        }
    }

    /// A fresh `Session` on the same password store is what a restart looks like.
    fn launch(&self) -> Session {
        Session::new(self.store.clone())
    }

    async fn sign_in(&self, session: &Session, password: &str) -> Result<SignedIn, HttpError> {
        let body = json!({ "password": password });
        session
            .open(&self.api, &self.config, "/api/v1/auth/login", body)
            .await
    }

    async fn status(&self, session: &Session) -> Status {
        session.status(&self.api, &self.config).await.unwrap()
    }

    fn count(&self, request: &str) -> usize {
        let fake = self.fake.lock().unwrap();
        fake.seen.iter().filter(|l| l.starts_with(request)).count()
    }
}

#[tokio::test]
async fn stays_signed_in_after_a_restart() {
    let test = Harness::new().await;
    test.sign_in(&test.launch(), "right").await.unwrap();
    assert_eq!(test.store.values(), ["refresh-1"]);

    let after_restart = test.launch();
    assert!(matches!(
        test.status(&after_restart).await,
        Status::SignedIn { .. }
    ));
    assert_eq!(test.store.values(), ["refresh-2"]);
}

#[tokio::test]
async fn requests_at_the_same_time_refresh_once() {
    let test = Harness::new().await;
    test.sign_in(&test.launch(), "right").await.unwrap();
    let session = test.launch();

    let (a, b, c) = tokio::join!(
        test.status(&session),
        test.status(&session),
        test.status(&session)
    );
    for status in [a, b, c] {
        assert!(matches!(status, Status::SignedIn { .. }));
    }
    assert_eq!(test.count("POST /api/v1/auth/refresh"), 1);
}

#[tokio::test]
async fn a_revoked_device_is_signed_out_and_forgets_its_token() {
    let test = Harness::new().await;
    let session = test.launch();
    test.sign_in(&session, "right").await.unwrap();
    test.fake.lock().unwrap().revoked = true;

    assert!(matches!(test.status(&session).await, Status::SignedOut));
    assert!(test.store.values().is_empty());
}

#[tokio::test]
async fn an_unreachable_server_does_not_sign_you_out() {
    let test = Harness::new().await;
    test.sign_in(&test.launch(), "right").await.unwrap();
    let mut away = test.config.clone();
    away.url = "http://127.0.0.1:1".into();
    test.store.set(&account(&away), "refresh-1").unwrap();

    let status = test.launch().status(&test.api, &away).await.unwrap();
    assert!(matches!(status, Status::Offline { .. }));
    assert_eq!(test.store.values().len(), 2);
}

#[tokio::test]
async fn nothing_secret_is_sent_to_a_replaced_server() {
    let test = Harness::new().await;
    let mut replaced = test.config.clone();
    replaced.instance_id = "expected".into();
    test.store.set(&account(&replaced), "refresh-1").unwrap();

    let session = test.launch();
    let status = session.status(&test.api, &replaced).await.unwrap();
    assert!(matches!(status, Status::Offline { .. }));
    let signed_in = session
        .open(&test.api, &replaced, "/api/v1/auth/login", json!({}))
        .await;
    assert!(matches!(signed_in, Err(HttpError::DifferentServer)));
    assert_eq!(test.count("POST"), 0);
}

#[tokio::test]
async fn shows_the_servers_reason_for_refusing() {
    let test = Harness::new().await;
    let refused = test.sign_in(&test.launch(), "nope").await;
    assert!(matches!(
        refused,
        Err(HttpError::Rejected { ref code, .. }) if code == "invalid_credentials"
    ));
    assert!(test.store.values().is_empty());
}

#[tokio::test]
async fn signing_out_forgets_the_token() {
    let test = Harness::new().await;
    let session = test.launch();
    test.sign_in(&session, "right").await.unwrap();

    session.sign_out(&test.api, &test.config).await.unwrap();
    assert!(test.store.values().is_empty());
    assert!(matches!(test.status(&session).await, Status::SignedOut));
    assert_eq!(test.count("POST /api/v1/auth/logout"), 1);
}

/// Run with a server that has no accounts yet:
/// `MOMENTUM_E2E_URL=… MOMENTUM_E2E_SETUP_CODE=… cargo test -p momentum-client -- --ignored`
#[tokio::test]
#[ignore = "needs a running server with no accounts"]
async fn works_against_a_real_server() {
    let url = std::env::var("MOMENTUM_E2E_URL").unwrap();
    let setup_code = std::env::var("MOMENTUM_E2E_SETUP_CODE").unwrap();
    let api = Api::new().unwrap();
    let meta = api.meta(&Url::parse(&url).unwrap()).await.unwrap();
    assert!(meta.setup_required, "use an empty database");
    let config = ServerConfig {
        url,
        instance_id: meta.instance_id,
        allow_insecure: false,
        device_id: None,
        user_id: None,
    };
    let device = json!({ "name": "Test", "platform": "other", "app_version": "0.1.0" });
    let credentials = json!({ "email": "e2e@momentum.test", "password": "e2e-only-password" });

    let store = Arc::new(MemoryStore::default());
    let mut body = credentials.clone();
    body["display_name"] = "E2E".into();
    body["setup_code"] = setup_code.into();
    body["device"] = device.clone();
    Session::new(store.clone())
        .open(&api, &config, "/api/v1/auth/bootstrap", body)
        .await
        .unwrap();

    // Restart: only the stored refresh token survives.
    let first = Session::new(store.clone());
    let status = first.status(&api, &config).await.unwrap();
    assert!(matches!(status, Status::SignedIn { .. }), "{status:?}");

    let second_store = Arc::new(MemoryStore::default());
    let second = Session::new(second_store.clone());
    let mut body = credentials;
    body["device"] = device;
    let signed_in = second
        .open(&api, &config, "/api/v1/auth/login", body)
        .await
        .unwrap();

    let revoke = ApiRequest {
        method: "DELETE".into(),
        path: format!("/api/v1/devices/{}", signed_in.device_id),
        ..ApiRequest::default()
    };
    assert_eq!(first.send(&api, &config, revoke).await.unwrap().status, 204);
    let status = second.status(&api, &config).await.unwrap();
    assert!(matches!(status, Status::SignedOut), "{status:?}");
    assert!(second_store.values().is_empty());

    first.sign_out_everywhere(&api, &config).await.unwrap();
    assert!(store.values().is_empty());
}
