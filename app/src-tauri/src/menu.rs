//! The macOS menu bar. The other platforms have none.

use tauri::menu::{AboutMetadata, Menu, PredefinedMenuItem as Item, Submenu};
use tauri::{AppHandle, Wry};

const APP_NAME: &str = "Project Vault";

pub(crate) fn app_menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let about = AboutMetadata {
        name: Some(APP_NAME.to_owned()),
        version: Some(env!("CARGO_PKG_VERSION").to_owned()),
        copyright: app.config().bundle.copyright.clone(),
        credits: Some("Local-first, privacy-first personal finance analyzer.".to_owned()),
        icon: app.default_window_icon().cloned(),
        ..AboutMetadata::default()
    };
    let separator = || Item::separator(app);
    let app_items = Submenu::with_items(
        app,
        APP_NAME,
        true,
        &[
            &Item::about(app, Some(&format!("About {APP_NAME}")), Some(about))?,
            &separator()?,
            &Item::services(app, None)?,
            &separator()?,
            &Item::hide(app, Some(&format!("Hide {APP_NAME}")))?,
            &Item::hide_others(app, None)?,
            &Item::show_all(app, None)?,
            &separator()?,
            &Item::quit(app, Some(&format!("Quit {APP_NAME}")))?,
        ],
    )?;
    // Without the edit items, the clipboard shortcuts do not reach the web page.
    let edit = Submenu::with_items(
        app,
        "Edit",
        true,
        &[
            &Item::undo(app, None)?,
            &Item::redo(app, None)?,
            &separator()?,
            &Item::cut(app, None)?,
            &Item::copy(app, None)?,
            &Item::paste(app, None)?,
            &Item::select_all(app, None)?,
        ],
    )?;
    let window = Submenu::with_items(
        app,
        "Window",
        true,
        &[
            &Item::minimize(app, None)?,
            &Item::maximize(app, None)?,
            &Item::fullscreen(app, None)?,
            &separator()?,
            &Item::close_window(app, None)?,
        ],
    )?;
    Menu::with_items(app, &[&app_items, &edit, &window])
}
