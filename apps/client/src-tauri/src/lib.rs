mod commands;
mod config_store;
mod http;
mod platform;
mod server_url;

use tauri::Manager;

/// Starts the app. Shared with future mobile targets.
pub fn run() {
    let builder = tauri::Builder::default();
    // Must be the first plugin, so a second launch exits before doing anything else.
    let builder = platform::single_instance(builder);

    let result = builder
        .setup(|app| {
            let directory = app.path().app_config_dir()?;
            app.manage(config_store::ConfigStore::load(directory));
            app.manage(http::Api::new()?);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_server_config,
            commands::check_server,
            commands::save_server,
            commands::forget_server,
            commands::api_request,
        ])
        .run(tauri::generate_context!());

    if let Err(error) = result {
        eprintln!("Momentum could not start: {error}");
        std::process::exit(1);
    }
}
