//! The macOS menu bar, in the app's language. The other platforms have none.

use tauri::menu::{AboutMetadata, Menu, PredefinedMenuItem as Item, Submenu};
use tauri::{AppHandle, Wry};
use vault_protocol::Language;

const APP_NAME: &str = "Project Vault";

/// Replaces the menu bar with one in `language`.
pub(crate) fn apply(app: &AppHandle, language: Language) {
    // At worst the menu stays as it was.
    let _ = app_menu(app, language).and_then(|menu| app.set_menu(menu));
}

fn app_menu(app: &AppHandle, language: Language) -> tauri::Result<Menu<Wry>> {
    let app_items = application(app, language)?;
    let edit = edit(app, language)?;
    let window = window(app, language)?;
    Menu::with_items(app, &[&app_items, &edit, &window])
}

fn application(app: &AppHandle, language: Language) -> tauri::Result<Submenu<Wry>> {
    let text = |english, german| Some(language.pick(english, german));
    let about = AboutMetadata {
        name: Some(APP_NAME.to_owned()),
        version: Some(env!("CARGO_PKG_VERSION").to_owned()),
        copyright: app.config().bundle.copyright.clone(),
        credits: text(
            "Local-first, privacy-first personal finance analyzer.",
            "Lokale Finanzanalyse, die deine Daten für sich behält.",
        )
        .map(str::to_owned),
        icon: app.default_window_icon().cloned(),
        ..AboutMetadata::default()
    };
    let separator = || Item::separator(app);
    Submenu::with_items(
        app,
        APP_NAME,
        true,
        &[
            &Item::about(
                app,
                text("About Project Vault", "Über Project Vault"),
                Some(about),
            )?,
            &separator()?,
            &Item::services(app, text("Services", "Dienste"))?,
            &separator()?,
            &Item::hide(app, text("Hide Project Vault", "Project Vault ausblenden"))?,
            &Item::hide_others(app, text("Hide Others", "Andere ausblenden"))?,
            &Item::show_all(app, text("Show All", "Alle einblenden"))?,
            &separator()?,
            &Item::quit(app, text("Quit Project Vault", "Project Vault beenden"))?,
        ],
    )
}

/// Without these items, the clipboard shortcuts do not reach the web page.
fn edit(app: &AppHandle, language: Language) -> tauri::Result<Submenu<Wry>> {
    let text = |english, german| Some(language.pick(english, german));
    Submenu::with_items(
        app,
        language.pick("Edit", "Bearbeiten"),
        true,
        &[
            &Item::undo(app, text("Undo", "Widerrufen"))?,
            &Item::redo(app, text("Redo", "Wiederholen"))?,
            &Item::separator(app)?,
            &Item::cut(app, text("Cut", "Ausschneiden"))?,
            &Item::copy(app, text("Copy", "Kopieren"))?,
            &Item::paste(app, text("Paste", "Einsetzen"))?,
            &Item::select_all(app, text("Select All", "Alles auswählen"))?,
        ],
    )
}

fn window(app: &AppHandle, language: Language) -> tauri::Result<Submenu<Wry>> {
    let text = |english, german| Some(language.pick(english, german));
    Submenu::with_items(
        app,
        language.pick("Window", "Fenster"),
        true,
        &[
            &Item::minimize(app, text("Minimize", "Im Dock ablegen"))?,
            &Item::maximize(app, text("Zoom", "Zoomen"))?,
            &Item::fullscreen(app, text("Toggle Full Screen", "Vollbildmodus"))?,
            &Item::separator(app)?,
            &Item::close_window(app, text("Close Window", "Fenster schließen"))?,
        ],
    )
}
