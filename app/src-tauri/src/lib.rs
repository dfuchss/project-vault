//! Tauri backend of Project Vault: the window, the machine-local settings and the vault file.

// Tauri hands commands their state and app handle by value.
#![allow(clippy::needless_pass_by_value)]

mod error;
#[cfg(target_os = "macos")]
mod menu;
mod preferences;
mod settings;
mod state;
#[cfg(feature = "ui-bridge")]
mod ui_bridge;
mod vault;
mod window;

use settings::{FOLDER_VARIABLE, SettingsStore};
use state::AppState;
use std::path::PathBuf;
use tauri::{App, Builder, Manager, Wry};

/// Builds and runs the application.
pub fn run() {
    let builder = with_menu(with_plugins(Builder::default()));
    builder
        .setup(setup)
        .invoke_handler(tauri::generate_handler![
            preferences::settings,
            preferences::set_theme,
            preferences::set_language,
            preferences::dismiss_hint,
            preferences::forget_recent_vault,
            vault::choose_new_vault,
            vault::choose_vault,
            vault::create_vault,
            vault::open_vault,
            vault::close_vault,
            vault::vault_status,
        ])
        .run(tauri::generate_context!())
        .unwrap_or_else(|error| panic!("error while running Project Vault: {error}"));
}

/// Adds the plugins; they are used from Rust only. The updater goes here once it exists.
fn with_plugins(builder: Builder<Wry>) -> Builder<Wry> {
    let builder = builder.plugin(tauri_plugin_dialog::init());
    // UI test runs may run next to the real app.
    if cfg!(feature = "ui-bridge") {
        return builder;
    }
    builder.plugin(tauri_plugin_single_instance::init(|app, _, _| {
        window::focus_main(app);
    }))
}

#[cfg(target_os = "macos")]
fn with_menu(builder: Builder<Wry>) -> Builder<Wry> {
    builder.menu(menu::app_menu)
}

#[cfg(not(target_os = "macos"))]
fn with_menu(builder: Builder<Wry>) -> Builder<Wry> {
    builder
}

fn setup(app: &mut App) -> Result<(), Box<dyn std::error::Error>> {
    // UI tests: no dock icon and no focus taken (see `ui_bridge`).
    #[cfg(all(feature = "ui-bridge", target_os = "macos"))]
    app.set_activation_policy(tauri::ActivationPolicy::Accessory);
    let state = AppState::new(SettingsStore::load(settings_folder(app)?));
    vault::reopen_last(&state);
    preferences::apply_theme(app.handle(), state.settings().theme);
    app.manage(state);
    window::create_main(app.handle())?;
    #[cfg(feature = "ui-bridge")]
    ui_bridge::start(app.handle());
    Ok(())
}

fn settings_folder(app: &App) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let override_folder = std::env::var_os(FOLDER_VARIABLE).map(PathBuf::from);
    if cfg!(feature = "ui-bridge") && override_folder.is_none() {
        return Err(format!("the UI tests must set {FOLDER_VARIABLE}").into());
    }
    let config_dir = app.path().config_dir()?;
    Ok(settings::folder_in(
        &config_dir,
        cfg!(debug_assertions),
        override_folder,
    ))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    /// The names in the lines of `text` between `start` and the next `end`.
    fn listed(text: &str, start: &str, end: &str) -> BTreeSet<String> {
        let (_, rest) = text.split_once(start).expect("the start of the list");
        let (list, _) = rest.split_once(end).expect("the end of the list");
        list.split(',')
            .map(|entry| entry.trim().trim_matches('"'))
            .filter(|entry| !entry.is_empty())
            .map(|entry| entry.rsplit("::").next().unwrap_or(entry).to_owned())
            .collect()
    }

    /// A command missing in `build.rs` could not be granted, and one missing in the capability
    /// would be refused at run time.
    #[test]
    fn command_manifest_matches_the_handler() {
        let handler = listed(include_str!("lib.rs"), "generate_handler![", "]");
        let manifest = listed(include_str!("../build.rs"), "&[&str] = &[", "]");
        assert!(handler.contains("vault_status"));
        assert_eq!(handler, manifest);
        let capability: serde_json::Value =
            serde_json::from_str(include_str!("../capabilities/main.json")).unwrap();
        let granted: BTreeSet<String> = capability["permissions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|permission| {
                let name = permission.as_str().unwrap().strip_prefix("allow-");
                name.expect("only the app's own commands").replace('-', "_")
            })
            .collect();
        assert_eq!(handler, granted);
    }

    /// The app must not reach the network from the web page.
    #[test]
    fn the_content_security_policy_names_no_outside_host() {
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let policy = config["app"]["security"]["csp"].as_str().unwrap();
        for source in policy.split([' ', ';']).filter(|part| part.contains("//")) {
            assert_eq!(source, "http://ipc.localhost");
        }
        assert!(!policy.contains('*'), "{policy}");
    }
}
