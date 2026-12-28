//! The functions the web interface may call.

use serde::Serialize;
use tauri::State;
use url::Url;

use crate::{
    config_store::{ConfigStore, ServerConfig},
    http::{Api, ApiRequest, ApiResponse, HttpError, Meta},
    server_url::{self, UrlError},
};

#[derive(Debug, Serialize)]
pub struct CommandError {
    code: &'static str,
    message: String,
}

impl CommandError {
    fn new(code: &'static str, message: impl ToString) -> Self {
        Self {
            code,
            message: message.to_string(),
        }
    }
}

impl From<UrlError> for CommandError {
    fn from(error: UrlError) -> Self {
        let code = match error {
            UrlError::NeedsInsecureOptIn => "needs_insecure_opt_in",
            _ => "invalid_url",
        };
        Self::new(code, error)
    }
}

impl From<HttpError> for CommandError {
    fn from(error: HttpError) -> Self {
        Self::new(error.code(), error)
    }
}

impl From<std::io::Error> for CommandError {
    fn from(error: std::io::Error) -> Self {
        Self::new("storage", format!("Could not save the setting: {error}"))
    }
}

#[derive(Debug, Serialize)]
pub struct CheckedServer {
    url: String,
    meta: Meta,
}

async fn check(
    api: &Api,
    input: &str,
    allow_insecure: bool,
) -> Result<CheckedServer, CommandError> {
    let url = server_url::parse(input, allow_insecure)?;
    let meta = api.meta(&url).await?;
    Ok(CheckedServer {
        url: url.origin().ascii_serialization(),
        meta,
    })
}

#[tauri::command]
pub fn get_server_config(store: State<'_, ConfigStore>) -> Option<ServerConfig> {
    store.get()
}

#[tauri::command]
pub async fn check_server(
    api: State<'_, Api>,
    url: String,
    allow_insecure: bool,
) -> Result<CheckedServer, CommandError> {
    check(&api, &url, allow_insecure).await
}

/// Checks again before saving, so only a working server is ever stored.
#[tauri::command]
pub async fn save_server(
    api: State<'_, Api>,
    store: State<'_, ConfigStore>,
    url: String,
    allow_insecure: bool,
) -> Result<ServerConfig, CommandError> {
    let checked = check(&api, &url, allow_insecure).await?;
    let config = ServerConfig {
        url: checked.url,
        instance_id: checked.meta.instance_id,
        allow_insecure,
    };
    store.set(config.clone())?;
    Ok(config)
}

#[tauri::command]
pub fn forget_server(store: State<'_, ConfigStore>) -> Result<(), CommandError> {
    Ok(store.clear()?)
}

#[tauri::command]
pub async fn api_request(
    api: State<'_, Api>,
    store: State<'_, ConfigStore>,
    request: ApiRequest,
) -> Result<ApiResponse, CommandError> {
    let config = store
        .get()
        .ok_or_else(|| CommandError::new("not_configured", "No server has been chosen yet."))?;
    let server = Url::parse(&config.url)
        .map_err(|_| CommandError::new("invalid_url", "The saved server address is invalid."))?;
    Ok(api.send(&server, request).await?)
}
