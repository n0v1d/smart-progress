mod commands;
mod config_store;
mod desktop_settings;
mod downloads;
mod http;
mod links;
mod offline;
mod platform;
mod reminders;
mod server_url;
mod session;
mod sync;
mod timer;

use tauri::Manager;

/// Starts the app. Shared with future mobile targets.
pub fn run() {
    let builder = tauri::Builder::default();
    // Must be the first plugin, so a second launch exits before doing anything else.
    let builder = platform::single_instance(builder);

    let app = platform::desktop::plugins(builder)
        // Opens a journey's links in the normal browser.
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            let directory = app.path().app_config_dir()?;
            app.manage(config_store::ConfigStore::load(directory));
            app.manage(http::Api::new()?);
            app.manage(session::Session::new(platform::credential_store()));
            app.manage(offline::Offline::new(app.path().app_data_dir()?));
            app.manage(timer::TimerState::default());
            platform::desktop::setup(app)?;
            platform::tray::start(app)?;
            reminders::start(app.handle().clone());
            sync::start(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_server_config,
            commands::check_server,
            commands::save_server,
            commands::forget_server,
            commands::api_request,
            commands::auth_status,
            commands::sign_in,
            commands::create_account,
            commands::sign_out,
            commands::set_timer,
            commands::save_download,
            commands::export_data,
            commands::sync_status,
            commands::sync_resolve,
            commands::sync_now,
            commands::get_desktop_settings,
            commands::set_desktop_settings,
            commands::take_link,
        ])
        .build(tauri::generate_context!());

    match app {
        Ok(app) => app.run(platform::desktop::on_event),
        Err(error) => {
            eprintln!("Momentum could not start: {error}");
            std::process::exit(1);
        }
    }
}
