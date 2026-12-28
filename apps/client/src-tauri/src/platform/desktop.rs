//! What a desktop app is expected to do: its window, menu, startup, a shortcut
//! that works from anywhere, and links that open it.

use std::sync::{Mutex, PoisonError};

use tauri::{App, AppHandle, Manager, RunEvent, Runtime, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt as _};
use tauri_plugin_deep_link::DeepLinkExt as _;
use tauri_plugin_global_shortcut::{GlobalShortcutExt as _, ShortcutState};
use tauri_plugin_window_state::StateFlags;

use super::tray::show_window;
use crate::{
    desktop_settings::{self, DesktopSettings},
    links,
};

const SHORTCUT: &str = "CmdOrCtrl+Shift+M";

/// Where the menu, a link or the shortcut asked to go, until the page takes it.
#[derive(Default)]
pub struct Destination(Mutex<Option<String>>);

impl Destination {
    pub fn take(&self) -> Option<String> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

/// Shows the window and asks the page to open a screen.
pub fn go<R: Runtime>(app: &AppHandle<R>, to: impl Into<String>) {
    *app.state::<Destination>()
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = Some(to.into());
    show_window(app);
    if let Some(window) = app.get_webview_window("main") {
        // Nothing from outside is put into the script: the page asks for the value.
        let _ = window.eval("window.dispatchEvent(new Event('momentum:go'))");
    }
}

pub fn plugins<R: Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    builder
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        go(app, "search");
                    }
                })
                .build(),
        )
        // Size and place are remembered; being hidden is not.
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(
                    StateFlags::SIZE
                        | StateFlags::POSITION
                        | StateFlags::MAXIMIZED
                        | StateFlags::FULLSCREEN,
                )
                .build(),
        )
}

pub fn setup<R: Runtime>(app: &App<R>) -> tauri::Result<()> {
    app.manage(Destination::default());
    #[cfg(target_os = "macos")]
    super::menu::install(app)?;

    let handle = app.handle().clone();
    app.deep_link().on_open_url(move |event| {
        if let Some(to) = event.urls().iter().find_map(links::route) {
            go(&handle, to);
        }
    });
    // Windows starts the app with the link already waiting.
    if let Ok(Some(urls)) = app.deep_link().get_current()
        && let Some(to) = urls.iter().find_map(links::route)
    {
        go(app.handle(), to);
    }

    if current(app.handle()).quick_shortcut {
        // Another program may own the keys; the app still works without them.
        let _ = app.global_shortcut().register(SHORTCUT);
    }
    Ok(())
}

pub fn current<R: Runtime>(app: &AppHandle<R>) -> DesktopSettings {
    let mut settings = app
        .path()
        .app_config_dir()
        .map(|directory| desktop_settings::load(&directory))
        .unwrap_or_default();
    // The system is the authority on what starts with it.
    if let Ok(enabled) = app.autolaunch().is_enabled() {
        settings.launch_at_startup = enabled;
    }
    settings
}

/// Carries out the choices and remembers them.
pub fn apply<R: Runtime>(app: &AppHandle<R>, settings: DesktopSettings) -> Result<(), String> {
    let before = current(app);
    if settings.launch_at_startup != before.launch_at_startup {
        let startup = app.autolaunch();
        if settings.launch_at_startup {
            startup.enable()
        } else {
            startup.disable()
        }
        .map_err(|error| format!("Could not change what starts with the computer: {error}"))?;
    }
    let shortcuts = app.global_shortcut();
    if settings.quick_shortcut && !shortcuts.is_registered(SHORTCUT) {
        shortcuts
            .register(SHORTCUT)
            .map_err(|_| "Another program is already using that shortcut.".to_owned())?;
    } else if !settings.quick_shortcut && shortcuts.is_registered(SHORTCUT) {
        shortcuts
            .unregister(SHORTCUT)
            .map_err(|error| format!("Could not release the shortcut: {error}"))?;
    }
    let directory = app
        .path()
        .app_config_dir()
        .map_err(|error| error.to_string())?;
    desktop_settings::save(&directory, settings)
        .map_err(|error| format!("Could not save the setting: {error}"))
}

/// Closing hides the window when the user wants the app to keep running, and on
/// macOS a click on the Dock icon brings it back.
pub fn on_event<R: Runtime>(app: &AppHandle<R>, event: RunEvent) {
    match event {
        RunEvent::WindowEvent {
            label,
            event: WindowEvent::CloseRequested { api, .. },
            ..
        } if current(app).close_to_tray => {
            api.prevent_close();
            if let Some(window) = app.get_webview_window(&label) {
                let _ = window.hide();
            }
        }
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => show_window(app),
        _ => {}
    }
}
