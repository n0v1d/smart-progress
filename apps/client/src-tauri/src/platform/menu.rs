//! The macOS menu bar. Without an Edit menu, copy and paste keys do nothing.

use tauri::{
    App, Runtime,
    menu::{Menu, MenuItem, PredefinedMenuItem, Submenu},
};

use super::desktop::go;

/// Menu items whose id starts with this open a screen.
const GO: &str = "go:";

pub fn install<R: Runtime>(app: &App<R>) -> tauri::Result<()> {
    let item = |to: &str, text: &str, keys: &str| {
        MenuItem::with_id(app, format!("{GO}{to}"), text, true, Some(keys))
    };
    let line = || PredefinedMenuItem::separator(app);

    let application = Submenu::with_items(
        app,
        "Momentum",
        true,
        &[
            &PredefinedMenuItem::about(app, None, None)?,
            &line()?,
            &item("/settings", "Settings…", "Cmd+,")?,
            &line()?,
            &PredefinedMenuItem::services(app, None)?,
            &line()?,
            &PredefinedMenuItem::hide(app, None)?,
            &PredefinedMenuItem::hide_others(app, None)?,
            &PredefinedMenuItem::show_all(app, None)?,
            &line()?,
            &PredefinedMenuItem::quit(app, None)?,
        ],
    )?;
    let file = Submenu::with_items(
        app,
        "File",
        true,
        &[
            &item("/journeys/new", "New Journey", "Cmd+N")?,
            &item("/journal?new=1", "New Journal Entry", "Cmd+Shift+N")?,
            &line()?,
            &PredefinedMenuItem::close_window(app, None)?,
        ],
    )?;
    let edit = Submenu::with_items(
        app,
        "Edit",
        true,
        &[
            &PredefinedMenuItem::undo(app, None)?,
            &PredefinedMenuItem::redo(app, None)?,
            &line()?,
            &PredefinedMenuItem::cut(app, None)?,
            &PredefinedMenuItem::copy(app, None)?,
            &PredefinedMenuItem::paste(app, None)?,
            &PredefinedMenuItem::select_all(app, None)?,
        ],
    )?;
    let view = Submenu::with_items(
        app,
        "View",
        true,
        &[
            &item("search", "Search…", "Cmd+K")?,
            &line()?,
            &item("/today", "Today", "Cmd+1")?,
            &item("/journeys", "Journeys", "Cmd+2")?,
            &item("/focus", "Focus", "Cmd+3")?,
            &item("/journal", "Journal", "Cmd+4")?,
            &item("/insights", "Insights", "Cmd+5")?,
            &item("/ideas", "Ideas", "Cmd+6")?,
            &line()?,
            &PredefinedMenuItem::fullscreen(app, None)?,
        ],
    )?;
    let window = Submenu::with_items(
        app,
        "Window",
        true,
        &[
            &PredefinedMenuItem::minimize(app, None)?,
            &PredefinedMenuItem::maximize(app, None)?,
        ],
    )?;

    app.set_menu(Menu::with_items(
        app,
        &[&application, &file, &edit, &view, &window],
    )?)?;
    app.on_menu_event(|app, event| {
        if let Some(to) = event.id.as_ref().strip_prefix(GO) {
            go(app, to);
        }
    });
    Ok(())
}
