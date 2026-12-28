//! The only place for operating-system specific code.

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
