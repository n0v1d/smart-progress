//! The only place for operating-system specific code.

mod credentials;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub mod desktop;
#[cfg(target_os = "macos")]
mod menu;
pub mod tray;

pub use credentials::credential_store;

/// How this system is described to the server.
pub const PLATFORM: &str = if cfg!(target_os = "macos") {
    "macos"
} else if cfg!(target_os = "windows") {
    "windows"
} else if cfg!(target_os = "linux") {
    "linux"
} else if cfg!(target_os = "ios") {
    "ios"
} else if cfg!(target_os = "android") {
    "android"
} else {
    "other"
};

/// The computer's name, which the user can change later in the device list.
pub fn device_name() -> String {
    let name: String = gethostname::gethostname()
        .to_string_lossy()
        .trim_end_matches(".local")
        .chars()
        .filter(|c| !c.is_control())
        .take(80)
        .collect();
    if name.trim().is_empty() {
        "This computer".into()
    } else {
        name
    }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub fn single_instance<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    use tauri::Manager;

    builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
        if let Some(window) = app.get_webview_window("main") {
            // Best effort: failing to raise the window is not worth stopping for.
            let _ = window.unminimize();
            let _ = window.show();
            let _ = window.set_focus();
        }
    }))
}

#[cfg(any(target_os = "android", target_os = "ios"))]
pub fn single_instance<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    builder
}
