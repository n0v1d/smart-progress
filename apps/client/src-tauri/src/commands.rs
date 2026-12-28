//! The functions the web interface may call.

use std::time::SystemTime;

use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::{AppHandle, Manager, State};
use url::Url;
use uuid::Uuid;

use crate::{
    config_store::{ConfigStore, ServerConfig},
    desktop_settings::DesktopSettings,
    downloads,
    http::{self, Api, ApiRequest, ApiResponse, HttpError, Limits, Meta},
    offline::{Live, Offline, SyncStatus},
    platform,
    server_url::{self, UrlError},
    session::{Session, Status},
    timer::{Timer, TimerState},
};

#[derive(Debug, Serialize)]
pub struct CommandError {
    code: String,
    message: String,
}

impl CommandError {
    fn new(code: impl Into<String>, message: impl ToString) -> Self {
        Self {
            code: code.into(),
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
        Self::new(error.code().to_owned(), error)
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
        device_id: None,
        user_id: None,
    };
    store.set(config.clone())?;
    Ok(config)
}

/// Signs out before forgetting the server, so no token is left behind.
#[tauri::command]
pub async fn forget_server(
    api: State<'_, Api>,
    store: State<'_, ConfigStore>,
    session: State<'_, Session>,
    offline: State<'_, Offline>,
) -> Result<(), CommandError> {
    if let Some(config) = store.get() {
        session.sign_out(&api, &config).await?;
        offline.forget(&config).await?;
    }
    Ok(store.clear()?)
}

fn configured(store: &ConfigStore) -> Result<ServerConfig, CommandError> {
    store
        .get()
        .ok_or_else(|| CommandError::new("not_configured", "No server has been chosen yet."))
}

#[tauri::command]
pub async fn auth_status(
    api: State<'_, Api>,
    store: State<'_, ConfigStore>,
    session: State<'_, Session>,
    offline: State<'_, Offline>,
) -> Result<Status, CommandError> {
    let mut config = configured(&store)?;
    Ok(match session.status(&api, &config).await? {
        Status::SignedIn { user } => {
            remember(&store, &mut config, &user)?;
            offline.keep_user(&config, &user).await?;
            Status::SignedIn { user }
        }
        Status::Offline { message, .. } => Status::Offline {
            message,
            user: offline.kept_user(&config).await?,
        },
        // For example, this device was signed out from another one. What was
        // read earlier should not stay on this computer.
        Status::SignedOut => {
            offline.forget(&config).await?;
            Status::SignedOut
        }
    })
}

/// Notes whose offline copy belongs to this sign-in.
fn remember(
    store: &ConfigStore,
    config: &mut ServerConfig,
    user: &Value,
) -> Result<(), CommandError> {
    let id = user["id"].as_str().map(str::to_owned);
    if id.is_some() && config.user_id != id {
        config.user_id = id;
        store.set(config.clone())?;
    }
    Ok(())
}

/// Signs in or creates an account, then remembers which device this is.
async fn open_session(
    api: &Api,
    store: &ConfigStore,
    session: &Session,
    endpoint: &str,
    mut body: Value,
) -> Result<Value, CommandError> {
    let mut config = configured(store)?;
    body["device"] = json!({
        "id": config.device_id,
        "name": platform::device_name(),
        "platform": platform::PLATFORM,
        "app_version": env!("CARGO_PKG_VERSION"),
    });
    let signed_in = session.open(api, &config, endpoint, body).await?;
    config.device_id = Some(signed_in.device_id);
    config.user_id = signed_in.user["id"].as_str().map(str::to_owned);
    store.set(config)?;
    Ok(signed_in.user)
}

#[tauri::command]
pub async fn sign_in(
    api: State<'_, Api>,
    store: State<'_, ConfigStore>,
    session: State<'_, Session>,
    email: String,
    password: String,
) -> Result<Value, CommandError> {
    let body = json!({ "email": email, "password": password });
    open_session(&api, &store, &session, "/api/v1/auth/login", body).await
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewAccount {
    email: String,
    password: String,
    display_name: String,
    timezone: Option<String>,
    /// Present when creating the first account on a new server.
    setup_code: Option<String>,
}

#[tauri::command]
pub async fn create_account(
    api: State<'_, Api>,
    store: State<'_, ConfigStore>,
    session: State<'_, Session>,
    account: NewAccount,
) -> Result<Value, CommandError> {
    let mut body = json!({
        "email": account.email,
        "password": account.password,
        "display_name": account.display_name,
        "timezone": account.timezone,
    });
    let endpoint = match account.setup_code {
        Some(code) => {
            body["setup_code"] = code.into();
            "/api/v1/auth/bootstrap"
        }
        None => "/api/v1/auth/register",
    };
    open_session(&api, &store, &session, endpoint, body).await
}

#[tauri::command]
pub async fn sign_out(
    api: State<'_, Api>,
    store: State<'_, ConfigStore>,
    session: State<'_, Session>,
    offline: State<'_, Offline>,
    everywhere: bool,
) -> Result<(), CommandError> {
    let config = configured(&store)?;
    if everywhere {
        session.sign_out_everywhere(&api, &config).await?;
    } else {
        session.sign_out(&api, &config).await?;
    }
    offline.forget(&config).await?;
    Ok(())
}

#[tauri::command]
pub async fn api_request(
    api: State<'_, Api>,
    store: State<'_, ConfigStore>,
    session: State<'_, Session>,
    offline: State<'_, Offline>,
    request: ApiRequest,
) -> Result<ApiResponse, CommandError> {
    let config = configured(&store)?;
    let server = Url::parse(&config.url)
        .map_err(|_| CommandError::new("invalid_url", "The saved server address is invalid."))?;
    http::check_web_request(&server, &request.path)?;
    // Version information is public, and must work while signed out.
    if request.path == "/api/v1/meta" {
        return Ok(api.send(&server, request, None).await?);
    }
    let remote = Live {
        api: &api,
        session: &session,
        config: &config,
    };
    Ok(offline.handle(&remote, &config, request).await?)
}

/// Whether the server is reachable and what is still to be sent.
#[tauri::command]
pub async fn sync_status(
    store: State<'_, ConfigStore>,
    offline: State<'_, Offline>,
) -> Result<SyncStatus, CommandError> {
    Ok(offline.status(&configured(&store)?).await?)
}

/// `retry`, `discard` or `overwrite` a change the server did not accept.
#[tauri::command]
pub async fn sync_resolve(
    api: State<'_, Api>,
    store: State<'_, ConfigStore>,
    session: State<'_, Session>,
    offline: State<'_, Offline>,
    id: String,
    action: String,
) -> Result<(), CommandError> {
    let config = configured(&store)?;
    let remote = Live {
        api: &api,
        session: &session,
        config: &config,
    };
    Ok(offline.resolve(&remote, &config, &id, &action).await?)
}

#[tauri::command]
pub async fn sync_now(
    api: State<'_, Api>,
    store: State<'_, ConfigStore>,
    session: State<'_, Session>,
    offline: State<'_, Offline>,
) -> Result<(), CommandError> {
    let config = configured(&store)?;
    let remote = Live {
        api: &api,
        session: &session,
        config: &config,
    };
    Ok(offline.tick(&remote, &config).await?)
}

/// Puts the running timer in the tray, or clears it.
#[tauri::command]
pub fn set_timer(app: AppHandle, state: State<'_, TimerState>, timer: Option<Timer>) {
    if let Some(announcement) = state.set(timer, SystemTime::now()) {
        platform::tray::announce(&app, &announcement);
    }
}

/// Saves an attachment to the Downloads folder and returns the file's name.
#[tauri::command]
pub fn save_download(app: AppHandle, name: String, data: String) -> Result<String, CommandError> {
    let bytes = STANDARD
        .decode(data)
        .map_err(|_| CommandError::new("bad_request", "The file could not be read."))?;
    save_in_downloads(&app, &name, &bytes)
}

/// Asks the server for a copy of the person's data and saves it in Downloads.
/// The web interface chooses only what to export, never the address.
#[tauri::command]
pub async fn export_data(
    app: AppHandle,
    api: State<'_, Api>,
    store: State<'_, ConfigStore>,
    session: State<'_, Session>,
    journey: Option<String>,
    format: Option<String>,
) -> Result<String, CommandError> {
    let config = configured(&store)?;
    let (path, name) = export_target(journey.as_deref(), format.as_deref())
        .ok_or_else(|| CommandError::new("bad_request", "That cannot be exported."))?;
    let request = ApiRequest {
        method: "GET".into(),
        path,
        ..ApiRequest::default()
    };
    let response = session
        .send_raw(&api, &config, request, Limits::EXPORT)
        .await?;
    if response.status != 200 {
        return Err(HttpError::Status(response.status).into());
    }
    save_in_downloads(&app, &name, &response.body)
}

/// The server path for an export and the name to save it under.
fn export_target(journey: Option<&str>, format: Option<&str>) -> Option<(String, String)> {
    let day = chrono::Local::now().format("%Y-%m-%d");
    let Some(journey) = journey else {
        return Some((
            "/api/v1/export".into(),
            format!("momentum-export-{day}.zip"),
        ));
    };
    let id = Uuid::parse_str(journey).ok()?;
    let format = match format {
        Some("csv") => "csv",
        Some("json") => "json",
        _ => return None,
    };
    Some((
        format!("/api/v1/journeys/{id}/export?format={format}"),
        format!("momentum-journey-{day}.{format}"),
    ))
}

fn save_in_downloads(app: &AppHandle, name: &str, bytes: &[u8]) -> Result<String, CommandError> {
    let directory = app
        .path()
        .download_dir()
        .map_err(|error| CommandError::new("storage", format!("No Downloads folder: {error}")))?;
    let path = downloads::save(&directory, name, bytes).map_err(|error| {
        CommandError::new("storage", format!("Could not save the file: {error}"))
    })?;
    Ok(path
        .file_name()
        .map_or_else(|| name.into(), |file| file.to_string_lossy().into_owned()))
}

#[tauri::command]
pub fn get_desktop_settings(app: AppHandle) -> DesktopSettings {
    platform::desktop::current(&app)
}

#[tauri::command]
pub fn set_desktop_settings(app: AppHandle, settings: DesktopSettings) -> Result<(), CommandError> {
    platform::desktop::apply(&app, settings)
        .map_err(|message| CommandError::new("desktop", message))
}

/// The screen the menu, a link or the shortcut asked for, if any.
#[tauri::command]
pub fn take_link(destination: State<'_, platform::desktop::Destination>) -> Option<String> {
    destination.take()
}

#[cfg(test)]
mod export_tests {
    use super::export_target;

    #[test]
    fn only_exports_can_be_asked_for() {
        let (path, name) = export_target(None, None).unwrap();
        assert_eq!(path, "/api/v1/export");
        assert!(name.ends_with(".zip"));
        let id = "01a2ba65-3eb5-7161-9ec7-c9e58404fe37";
        let (path, name) = export_target(Some(id), Some("csv")).unwrap();
        assert_eq!(path, format!("/api/v1/journeys/{id}/export?format=csv"));
        assert!(name.ends_with(".csv"));
        assert!(export_target(Some("../../me"), Some("csv")).is_none());
        assert!(export_target(Some(id), Some("exe")).is_none());
    }
}
