//! All network traffic. The web interface never talks to the server itself.

use std::{collections::BTreeMap, time::Duration};

use reqwest::{Method, header, redirect};
use serde::{Deserialize, Serialize};
use url::Url;

/// The API version this app speaks.
const API_VERSION: u32 = 1;
const MAX_RESPONSE_BYTES: usize = 10 * 1024 * 1024;
/// Request headers the web interface may set. `Authorization` is not one of them.
const FORWARDED_HEADERS: [&str; 3] = ["accept", "content-type", "idempotency-key"];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Meta {
    pub service: String,
    pub instance_id: String,
    pub server_version: String,
    pub api_version: u32,
    pub min_client_version: String,
    #[serde(default)]
    pub setup_required: bool,
    #[serde(default)]
    pub registration_open: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ApiRequest {
    pub method: String,
    pub path: String,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    pub body: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ApiResponse {
    pub status: u16,
    pub headers: BTreeMap<String, String>,
    pub body: String,
}

/// An answer whose body is not necessarily text.
pub struct RawResponse {
    pub status: u16,
    pub headers: BTreeMap<String, String>,
    pub body: Vec<u8>,
}

impl From<RawResponse> for ApiResponse {
    fn from(raw: RawResponse) -> Self {
        Self {
            status: raw.status,
            headers: raw.headers,
            body: String::from_utf8_lossy(&raw.body).into_owned(),
        }
    }
}

/// How much to accept and how long to wait for it.
#[derive(Clone, Copy)]
pub struct Limits {
    pub bytes: usize,
    pub time: Duration,
}

impl Limits {
    pub const ORDINARY: Self = Self {
        bytes: MAX_RESPONSE_BYTES,
        time: Duration::from_secs(15),
    };
    /// Everything a person has stored, attachments included.
    pub const EXPORT: Self = Self {
        bytes: 512 * 1024 * 1024,
        time: Duration::from_secs(5 * 60),
    };
}

#[derive(Debug, thiserror::Error)]
pub enum HttpError {
    #[error("Could not reach the server. Check the address and that the server is running. ({0})")]
    Unreachable(String),
    #[error("The server took too long to answer.")]
    Timeout,
    #[error(
        "The server redirected the request. A sign-in wall such as Cloudflare Access may be in front of it."
    )]
    Redirected,
    #[error("That address answered, but it is not a Momentum server.")]
    NotMomentum,
    #[error(
        "The server returned a web page. A login page or browser challenge may be in front of it."
    )]
    WebPage,
    #[error("The server reported an error (HTTP {0}).")]
    Status(u16),
    #[error("This server speaks a different API version. Update the app or the server.")]
    IncompatibleApi,
    #[error("This server needs version {0} or newer of the app.")]
    AppTooOld(String),
    #[error("The server's answer was too large.")]
    TooLarge,
    #[error("The app tried to send an invalid request.")]
    BadRequest,
    #[error("You're offline. This needs the server.")]
    Offline,
    #[error("Could not use this computer's offline copy. ({0})")]
    Cache(String),
    #[error("Sign in again.")]
    SignedOut,
    #[error(
        "This address now leads to a different installation, so nothing was sent to it. Change the server to continue."
    )]
    DifferentServer,
    /// The server said no, for a reason the user can act on.
    #[error("{message}")]
    Rejected { code: String, message: String },
    #[error("Could not use the system's password store. ({0})")]
    Storage(String),
}

impl HttpError {
    pub fn code(&self) -> &str {
        match self {
            Self::Unreachable(_) => "unreachable",
            Self::Timeout => "timeout",
            Self::Redirected => "redirected",
            Self::NotMomentum => "not_momentum",
            Self::WebPage => "web_page",
            Self::Status(_) => "server_error",
            Self::IncompatibleApi => "incompatible_api",
            Self::AppTooOld(_) => "app_too_old",
            Self::TooLarge => "too_large",
            Self::BadRequest => "bad_request",
            Self::SignedOut => "signed_out",
            Self::Offline => "offline",
            Self::Cache(_) => "offline_copy",
            Self::DifferentServer => "different_server",
            Self::Rejected { code, .. } => code,
            Self::Storage(_) => "credential_store",
        }
    }
}

impl From<reqwest::Error> for HttpError {
    fn from(error: reqwest::Error) -> Self {
        if error.is_timeout() {
            return Self::Timeout;
        }
        // The last cause is the useful one, for example a certificate problem.
        let mut cause: &dyn std::error::Error = &error;
        while let Some(source) = cause.source() {
            cause = source;
        }
        Self::Unreachable(cause.to_string())
    }
}

pub struct Api {
    client: reqwest::Client,
}

impl Api {
    pub fn new() -> Result<Self, reqwest::Error> {
        let client = reqwest::Client::builder()
            .user_agent(concat!("momentum-desktop/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(Duration::from_secs(5))
            // Following a redirect could send credentials somewhere else.
            .redirect(redirect::Policy::none())
            .build()?;
        Ok(Self { client })
    }

    /// Asks a server who it is and checks that this app can work with it.
    pub async fn meta(&self, server: &Url) -> Result<Meta, HttpError> {
        let request = ApiRequest {
            method: "GET".into(),
            path: "/api/v1/meta".into(),
            ..ApiRequest::default()
        };
        let response = self.send(server, request, None).await?;

        if response
            .headers
            .get("content-type")
            .is_some_and(|value| value.starts_with("text/html"))
        {
            return Err(HttpError::WebPage);
        }
        match response.status {
            200 => {}
            404 => return Err(HttpError::NotMomentum),
            status => return Err(HttpError::Status(status)),
        }
        let meta: Meta =
            serde_json::from_str(&response.body).map_err(|_| HttpError::NotMomentum)?;
        check_compatibility(&meta, env!("CARGO_PKG_VERSION"))?;
        Ok(meta)
    }

    /// Sends a request to the configured server. Only paths under `/api/` are allowed.
    pub async fn send(
        &self,
        server: &Url,
        request: ApiRequest,
        access_token: Option<&str>,
    ) -> Result<ApiResponse, HttpError> {
        self.send_raw(server, request, access_token, Limits::ORDINARY)
            .await
            .map(Into::into)
    }

    /// `send` for answers that are files.
    pub async fn send_raw(
        &self,
        server: &Url,
        request: ApiRequest,
        access_token: Option<&str>,
        limits: Limits,
    ) -> Result<RawResponse, HttpError> {
        let url = resolve(server, &request.path)?;
        let method = match request.method.to_ascii_uppercase().as_str() {
            "GET" => Method::GET,
            "POST" => Method::POST,
            "PUT" => Method::PUT,
            "PATCH" => Method::PATCH,
            "DELETE" => Method::DELETE,
            _ => return Err(HttpError::BadRequest),
        };

        let mut builder = self.client.request(method, url).timeout(limits.time);
        if let Some(token) = access_token {
            builder = builder.bearer_auth(token);
        }
        for (name, value) in &request.headers {
            if FORWARDED_HEADERS.contains(&name.to_ascii_lowercase().as_str()) {
                builder = builder.header(name, value);
            }
        }
        if let Some(body) = request.body {
            builder = builder.body(body);
        }

        let mut response = builder.send().await?;
        let status = response.status();
        if status.is_redirection() {
            return Err(HttpError::Redirected);
        }
        let headers = [
            header::CONTENT_TYPE,
            header::HeaderName::from_static("x-request-id"),
        ]
        .into_iter()
        .filter_map(|name| {
            let value = response.headers().get(&name)?.to_str().ok()?;
            Some((name.as_str().to_owned(), value.to_owned()))
        })
        .collect();

        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            if body.len() + chunk.len() > limits.bytes {
                return Err(HttpError::TooLarge);
            }
            body.extend_from_slice(&chunk);
        }

        Ok(RawResponse {
            status: status.as_u16(),
            headers,
            body,
        })
    }
}

/// The web interface may not call the sign-in endpoints itself, because their
/// answers contain tokens. It asks the core to sign in instead.
pub fn check_web_request(server: &Url, path: &str) -> Result<(), HttpError> {
    let url = resolve(server, path)?;
    // Refusing `%` and `//` means no disguised spelling can slip past the check.
    let path = url.path();
    if path.contains('%') || path.contains("//") || path.starts_with("/api/v1/auth") {
        return Err(HttpError::BadRequest);
    }
    Ok(())
}

fn resolve(server: &Url, path: &str) -> Result<Url, HttpError> {
    if !path.starts_with("/api/") || path.contains('\\') {
        return Err(HttpError::BadRequest);
    }
    let url = server.join(path).map_err(|_| HttpError::BadRequest)?;
    // Parsing resolves `..` segments, so check again afterwards.
    if url.origin() != server.origin() || !url.path().starts_with("/api/") {
        return Err(HttpError::BadRequest);
    }
    Ok(url)
}

fn check_compatibility(meta: &Meta, app_version: &str) -> Result<(), HttpError> {
    if meta.service != "momentum" {
        return Err(HttpError::NotMomentum);
    }
    if meta.api_version != API_VERSION {
        return Err(HttpError::IncompatibleApi);
    }
    let minimum =
        semver::Version::parse(&meta.min_client_version).map_err(|_| HttpError::NotMomentum)?;
    let current = semver::Version::parse(app_version).map_err(|_| HttpError::IncompatibleApi)?;
    if current < minimum {
        return Err(HttpError::AppTooOld(meta.min_client_version.clone()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };

    use super::*;

    fn server() -> Url {
        Url::parse("https://momentum.example.com").unwrap()
    }

    /// Answers one request with `response` and returns the server's address.
    async fn one_shot(response: String) -> Url {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut buffer = [0u8; 2048];
            let _ = stream.read(&mut buffer).await;
            stream.write_all(response.as_bytes()).await.unwrap();
        });
        Url::parse(&format!("http://{address}")).unwrap()
    }

    fn reply(status: &str, content_type: &str, body: &str) -> String {
        format!(
            "HTTP/1.1 {status}\r\ncontent-type: {content_type}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
            body.len()
        )
    }

    fn meta_body(api_version: u32, minimum: &str) -> String {
        format!(
            r#"{{"service":"momentum","instance_id":"id-1","server_version":"0.1.0","api_version":{api_version},"min_client_version":"{minimum}"}}"#
        )
    }

    async fn meta_from(response: String) -> Result<Meta, HttpError> {
        let url = one_shot(response).await;
        Api::new().unwrap().meta(&url).await
    }

    #[test]
    fn only_api_paths_on_the_configured_server_are_reachable() {
        assert!(resolve(&server(), "/api/v1/meta?x=1").is_ok());
        for path in [
            "/health/live",
            "//evil.example/api/",
            "https://evil.example/api/v1",
            "/api/../admin",
            "/api/%2e%2e/admin",
            "/api/..\\admin",
        ] {
            assert!(resolve(&server(), path).is_err(), "{path}");
        }
    }

    #[test]
    fn the_web_interface_cannot_reach_sign_in_endpoints() {
        assert!(check_web_request(&server(), "/api/v1/me").is_ok());
        assert!(check_web_request(&server(), "/api/v1/devices?next=%2F").is_ok());
        for path in [
            "/api/v1/auth/login",
            "/api/v1/auth/refresh",
            "/api/v1/%61uth/refresh",
            "/api/v1//auth/refresh",
            "/api/v1/me/../auth/refresh",
        ] {
            assert!(check_web_request(&server(), path).is_err(), "{path}");
        }
    }

    #[tokio::test]
    async fn a_file_keeps_its_bytes_and_has_a_size_limit() {
        // Not valid text, as a zip is not.
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move {
            for _ in 0..2 {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut buffer = [0u8; 2048];
                let _ = stream.read(&mut buffer).await;
                let mut answer =
                    b"HTTP/1.1 200 OK\r\ncontent-length: 4\r\nconnection: close\r\n\r\n".to_vec();
                answer.extend([0x50, 0x4b, 0xff, 0x00]);
                stream.write_all(&answer).await.unwrap();
            }
        });
        let url = Url::parse(&format!("http://{address}")).unwrap();
        let api = Api::new().unwrap();
        let request = ApiRequest {
            method: "GET".into(),
            path: "/api/v1/export".into(),
            ..ApiRequest::default()
        };
        let file = api
            .send_raw(&url, request.clone(), None, Limits::EXPORT)
            .await
            .unwrap();
        assert_eq!(file.body, [0x50, 0x4b, 0xff, 0x00]);
        let small = Limits {
            bytes: 3,
            ..Limits::EXPORT
        };
        assert!(matches!(
            api.send_raw(&url, request, None, small).await,
            Err(HttpError::TooLarge)
        ));
    }

    #[tokio::test]
    async fn accepts_a_compatible_server() {
        let meta = meta_from(reply("200 OK", "application/json", &meta_body(1, "0.1.0"))).await;
        assert_eq!(meta.unwrap().instance_id, "id-1");
    }

    #[tokio::test]
    async fn explains_incompatible_servers() {
        let newer = meta_from(reply("200 OK", "application/json", &meta_body(2, "0.1.0"))).await;
        assert!(matches!(newer, Err(HttpError::IncompatibleApi)));

        let strict = meta_from(reply("200 OK", "application/json", &meta_body(1, "9.0.0"))).await;
        assert!(matches!(strict, Err(HttpError::AppTooOld(_))));
    }

    #[tokio::test]
    async fn detects_things_that_are_not_momentum() {
        let page = meta_from(reply("200 OK", "text/html", "<html></html>")).await;
        assert!(matches!(page, Err(HttpError::WebPage)));

        let other = meta_from(reply("200 OK", "application/json", "{}")).await;
        assert!(matches!(other, Err(HttpError::NotMomentum)));

        let wall = meta_from(
            "HTTP/1.1 302 Found\r\nlocation: https://login.example\r\ncontent-length: 0\r\n\r\n"
                .into(),
        )
        .await;
        assert!(matches!(wall, Err(HttpError::Redirected)));
    }

    #[tokio::test]
    async fn reports_an_unreachable_server() {
        let nothing = Url::parse("http://127.0.0.1:1").unwrap();
        let result = Api::new().unwrap().meta(&nothing).await;
        assert!(matches!(result, Err(HttpError::Unreachable(_))));
    }
}
