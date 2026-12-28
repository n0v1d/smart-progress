//! The menu bar or system tray item, which carries the running timer.

use std::{
    thread,
    time::{Duration, SystemTime},
};

use tauri::{
    App, AppHandle, Manager, Runtime,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent},
};
use tauri_plugin_notification::NotificationExt;

use crate::timer::{Announcement, TimerState};

pub fn notify<R: Runtime>(app: &AppHandle<R>, title: &str, body: &str) {
    // Best effort: notifications may be switched off for the app.
    let _ = app.notification().builder().title(title).body(body).show();
}

pub fn announce<R: Runtime>(app: &AppHandle<R>, announcement: &Announcement) {
    notify(app, announcement.title, &announcement.body);
}

pub(super) fn show_window<R: Runtime>(app: &AppHandle<R>) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn build<R: Runtime>(app: &App<R>) -> tauri::Result<TrayIcon<R>> {
    let open = MenuItem::with_id(app, "open", "Open Momentum", true, None::<&str>)?;
    let focus = MenuItem::with_id(app, "focus", "Focus Timer", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Momentum", true, None::<&str>)?;
    let mut tray = TrayIconBuilder::with_id("timer")
        .menu(&Menu::with_items(app, &[&open, &focus, &quit])?)
        // On Windows a click opens the app and the menu is on the right button.
        .show_menu_on_left_click(!cfg!(target_os = "windows"))
        .on_tray_icon_event(|tray, event| {
            if cfg!(target_os = "windows")
                && let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } = event
            {
                show_window(tray.app_handle());
            }
        })
        .tooltip("Momentum")
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_window(app),
            "focus" => super::desktop::go(app, "/focus"),
            "quit" => app.exit(0),
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)
}

/// Adds the tray item and keeps its text in step with the timer. macOS and Linux
/// show the text beside the icon; Windows shows it when the pointer is over it.
pub fn start<R: Runtime>(app: &App<R>) -> tauri::Result<()> {
    let tray = build(app)?;
    let handle = app.handle().clone();
    thread::spawn(move || {
        let mut shown = String::new();
        loop {
            thread::sleep(Duration::from_millis(500));
            let (text, announcement) = handle.state::<TimerState>().tick(SystemTime::now());
            if let Some(announcement) = announcement {
                announce(&handle, &announcement);
            }
            if text != shown {
                // Failing to redraw the tray is not worth stopping for.
                let _ = tray.set_title(Some(&text));
                let tooltip = if text.is_empty() {
                    "Momentum".into()
                } else {
                    format!("Momentum {text}")
                };
                let _ = tray.set_tooltip(Some(tooltip));
                shown = text;
            }
        }
    });
    Ok(())
}
