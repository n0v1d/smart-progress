//! Every few seconds: send what is waiting and notice changes made elsewhere.

use std::{thread, time::Duration};

use tauri::{AppHandle, Manager, Runtime};

use crate::{
    config_store::ConfigStore,
    http::Api,
    offline::{Live, Offline},
    session::Session,
};

const EVERY: Duration = Duration::from_secs(10);

pub fn start<R: Runtime>(app: AppHandle<R>) {
    thread::spawn(move || {
        loop {
            if let Some(config) = app.state::<ConfigStore>().get() {
                let remote = Live {
                    api: &app.state::<Api>(),
                    session: &app.state::<Session>(),
                    config: &config,
                };
                // Signed out or a damaged file: the screens report it.
                let _ =
                    tauri::async_runtime::block_on(app.state::<Offline>().tick(&remote, &config));
            }
            thread::sleep(EVERY);
        }
    });
}
