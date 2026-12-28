//! Signing in and staying signed in. Tokens live here and in the system's
//! password store, never in the web interface.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::sync::Mutex;
use url::Url;

use crate::{
    config_store::ServerConfig,
    http::{Api, ApiRequest, ApiResponse, HttpError, Limits, RawResponse},
};

/// Where the refresh token is kept between launches.
pub trait SecretStore: Send + Sync {
    fn get(&self, account: &str) -> Result<Option<String>, String>;
    fn set(&self, account: &str, secret: &str) -> Result<(), String>;
    fn delete(&self, account: &str) -> Result<(), String>;
}

/// Refresh a little early, so a token does not expire on its way to the server.
const EXPIRY_MARGIN: Duration = Duration::from_secs(30);

struct Tokens {
    account: String,
    refresh: String,
    access: Option<(String, Instant)>,
}

#[derive(Deserialize)]
struct AuthResponse {
    access_token: String,
    expires_in: u64,
    refresh_token: String,
    device_id: String,
    user: Value,
}

#[derive(Debug, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Status {
    SignedOut,
    SignedIn {
        user: Value,
    },
    /// Signed in as far as this device knows, but the server cannot confirm it.
    Offline {
        message: String,
        /// From the offline copy, so the app can still be used.
        user: Option<Value>,
    },
}

pub struct SignedIn {
    pub user: Value,
    pub device_id: String,
}

pub struct Session {
    store: Arc<dyn SecretStore>,
    /// Held while refreshing, so only one refresh runs at a time.
    tokens: Mutex<Option<Tokens>>,
}

impl Session {
    pub fn new(store: Arc<dyn SecretStore>) -> Self {
        Self {
            store,
            tokens: Mutex::new(None),
        }
    }

    /// Sends a request as the signed-in user, refreshing the access token if needed.
    pub async fn send(
        &self,
        api: &Api,
        config: &ServerConfig,
        request: ApiRequest,
    ) -> Result<ApiResponse, HttpError> {
        self.send_raw(api, config, request, Limits::ORDINARY)
            .await
            .map(Into::into)
    }

    /// `send` for answers that are files.
    pub async fn send_raw(
        &self,
        api: &Api,
        config: &ServerConfig,
        request: ApiRequest,
        limits: Limits,
    ) -> Result<RawResponse, HttpError> {
        let server = server_url(config)?;
        let token = self.access_token(api, config, None).await?;
        let response = api
            .send_raw(&server, request.clone(), Some(&token), limits)
            .await?;
        if response.status != 401 {
            return Ok(response);
        }
        // Rejected before doing anything, so sending it again is safe.
        let token = self.access_token(api, config, Some(&token)).await?;
        let response = api.send_raw(&server, request, Some(&token), limits).await?;
        if response.status == 401 {
            self.clear(config).await?;
            return Err(HttpError::SignedOut);
        }
        Ok(response)
    }

    /// Asks the server who is signed in.
    pub async fn status(&self, api: &Api, config: &ServerConfig) -> Result<Status, HttpError> {
        let request = ApiRequest {
            method: "GET".into(),
            path: "/api/v1/me".into(),
            ..ApiRequest::default()
        };
        Ok(match self.send(api, config, request).await {
            Ok(response) if response.status == 200 => Status::SignedIn {
                user: serde_json::from_str(&response.body).map_err(|_| HttpError::NotMomentum)?,
            },
            Ok(response) => Status::Offline {
                message: rejection(&response).to_string(),
                user: None,
            },
            Err(HttpError::SignedOut) => Status::SignedOut,
            Err(error @ HttpError::Storage(_)) => return Err(error),
            Err(error) => Status::Offline {
                message: error.to_string(),
                user: None,
            },
        })
    }

    /// Signs in or creates an account. `endpoint` is one of `/api/v1/auth/…`.
    pub async fn open(
        &self,
        api: &Api,
        config: &ServerConfig,
        endpoint: &str,
        body: Value,
    ) -> Result<SignedIn, HttpError> {
        let server = server_url(config)?;
        confirm_installation(api, config, &server).await?;
        let mut tokens = self.tokens.lock().await;
        let response = api.send(&server, post(endpoint, &body), None).await?;
        if response.status != 200 {
            return Err(rejection(&response));
        }
        let answer: AuthResponse =
            serde_json::from_str(&response.body).map_err(|_| HttpError::NotMomentum)?;
        let account = account(config);
        self.save(&account, &answer.refresh_token).await?;
        *tokens = Some(Tokens {
            account,
            refresh: answer.refresh_token,
            access: Some((
                answer.access_token,
                Instant::now() + Duration::from_secs(answer.expires_in),
            )),
        });
        Ok(SignedIn {
            user: answer.user,
            device_id: answer.device_id,
        })
    }

    /// Signs this device out. It is forgotten here even if the server is away.
    pub async fn sign_out(&self, api: &Api, config: &ServerConfig) -> Result<(), HttpError> {
        // Best effort: an unreachable server must not keep someone signed in here.
        let _ = self
            .send(api, config, post("/api/v1/auth/logout", &Value::Null))
            .await;
        self.clear(config).await
    }

    /// Signs out every device. Fails, and stays signed in, if the server did not do it.
    pub async fn sign_out_everywhere(
        &self,
        api: &Api,
        config: &ServerConfig,
    ) -> Result<(), HttpError> {
        // The sign-in endpoints answer 401 themselves, so `send` handles them like any other.
        let response = self
            .send(api, config, post("/api/v1/auth/logout-all", &Value::Null))
            .await?;
        if response.status != 204 {
            return Err(rejection(&response));
        }
        self.clear(config).await
    }

    /// Returns a usable access token. `rejected` is one the server just refused.
    async fn access_token(
        &self,
        api: &Api,
        config: &ServerConfig,
        rejected: Option<&str>,
    ) -> Result<String, HttpError> {
        let account = account(config);
        let mut tokens = self.tokens.lock().await;
        if tokens.as_ref().is_none_or(|t| t.account != account) {
            let refresh = self.load(&account).await?.ok_or(HttpError::SignedOut)?;
            *tokens = Some(Tokens {
                account: account.clone(),
                refresh,
                access: None,
            });
        }
        let current = tokens.as_mut().ok_or(HttpError::SignedOut)?;
        if let Some((access, until)) = &current.access {
            // Another request may have refreshed while this one was waiting.
            if rejected != Some(access.as_str()) && *until > Instant::now() + EXPIRY_MARGIN {
                return Ok(access.clone());
            }
        }

        let server = server_url(config)?;
        confirm_installation(api, config, &server).await?;
        let body = json!({ "refresh_token": current.refresh });
        let response = api
            .send(&server, post("/api/v1/auth/refresh", &body), None)
            .await?;
        match response.status {
            200 => {}
            401 => {
                *tokens = None;
                self.delete(&account).await?;
                return Err(HttpError::SignedOut);
            }
            _ => return Err(rejection(&response)),
        }
        let answer: AuthResponse =
            serde_json::from_str(&response.body).map_err(|_| HttpError::NotMomentum)?;
        current.refresh = answer.refresh_token;
        current.access = Some((
            answer.access_token.clone(),
            Instant::now() + Duration::from_secs(answer.expires_in),
        ));
        // The old token is already spent, so carry on even if saving fails: the
        // session works until the app closes.
        if let Err(error) = self.save(&account, &current.refresh).await {
            eprintln!("Momentum: {error}");
        }
        Ok(answer.access_token)
    }

    async fn clear(&self, config: &ServerConfig) -> Result<(), HttpError> {
        *self.tokens.lock().await = None;
        self.delete(&account(config)).await
    }

    async fn load(&self, account: &str) -> Result<Option<String>, HttpError> {
        let account = account.to_owned();
        self.blocking(move |store| store.get(&account)).await
    }

    async fn save(&self, account: &str, secret: &str) -> Result<(), HttpError> {
        let (account, secret) = (account.to_owned(), secret.to_owned());
        self.blocking(move |store| store.set(&account, &secret))
            .await
    }

    async fn delete(&self, account: &str) -> Result<(), HttpError> {
        let account = account.to_owned();
        self.blocking(move |store| store.delete(&account)).await
    }

    /// The password store may wait for the user, so keep it off the async threads.
    async fn blocking<T: Send + 'static>(
        &self,
        work: impl FnOnce(&dyn SecretStore) -> Result<T, String> + Send + 'static,
    ) -> Result<T, HttpError> {
        let store = Arc::clone(&self.store);
        tokio::task::spawn_blocking(move || work(store.as_ref()))
            .await
            .map_err(|error| HttpError::Storage(error.to_string()))?
            .map_err(HttpError::Storage)
    }
}

/// Includes the address, so a server cannot obtain another's token by claiming its id.
fn account(config: &ServerConfig) -> String {
    format!("{} {}", config.url, config.instance_id)
}

fn server_url(config: &ServerConfig) -> Result<Url, HttpError> {
    Url::parse(&config.url).map_err(|_| HttpError::BadRequest)
}

/// Checked before any password or refresh token is sent.
async fn confirm_installation(
    api: &Api,
    config: &ServerConfig,
    server: &Url,
) -> Result<(), HttpError> {
    if api.meta(server).await?.instance_id == config.instance_id {
        Ok(())
    } else {
        Err(HttpError::DifferentServer)
    }
}

fn post(path: &str, body: &Value) -> ApiRequest {
    let body = (!body.is_null()).then(|| body.to_string());
    ApiRequest {
        method: "POST".into(),
        path: path.into(),
        headers: body
            .iter()
            .map(|_| ("content-type".into(), "application/json".into()))
            .collect(),
        body,
    }
}

/// Turns the server's problem document into something to show.
fn rejection(response: &ApiResponse) -> HttpError {
    let Ok(problem) = serde_json::from_str::<Value>(&response.body) else {
        return HttpError::Status(response.status);
    };
    let text = |value: &Value| value.as_str().map(str::to_owned);
    let Some(code) = text(&problem["code"]) else {
        return HttpError::Status(response.status);
    };
    // The first field's message says more than "some fields are not valid".
    let message = text(&problem["errors"][0]["message"])
        .or_else(|| text(&problem["title"]))
        .unwrap_or_else(|| format!("The server reported an error (HTTP {}).", response.status));
    HttpError::Rejected { code, message }
}

#[cfg(test)]
mod tests;
