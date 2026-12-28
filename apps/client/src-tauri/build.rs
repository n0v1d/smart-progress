// Listing the commands here makes each one need an explicit permission in
// capabilities/, instead of being callable by default.
fn main() {
    let commands = tauri_build::AppManifest::new().commands(&[
        "get_server_config",
        "check_server",
        "save_server",
        "forget_server",
        "api_request",
        "auth_status",
        "sign_in",
        "create_account",
        "sign_out",
        "set_timer",
        "save_download",
        "export_data",
        "sync_status",
        "sync_resolve",
        "sync_now",
        "get_desktop_settings",
        "set_desktop_settings",
        "take_link",
    ]);
    if let Err(error) =
        tauri_build::try_build(tauri_build::Attributes::new().app_manifest(commands))
    {
        panic!("tauri build script failed: {error:#}");
    }
}
