//! Tauri backend of Project Vault: the window, the machine-local settings and the vault file.

// Tauri hands commands their state and app handle by value.
#![allow(clippy::needless_pass_by_value)]

mod commands;
#[cfg(feature = "ui-bridge")]
mod demo;
mod error;
#[cfg(target_os = "macos")]
mod menu;
mod preferences;
mod self_install;
mod settings;
mod state;
#[cfg(feature = "ui-bridge")]
mod ui_bridge;
mod updates;
mod vault;
mod window;

use settings::{FOLDER_VARIABLE, SettingsStore};
use state::AppState;
use std::path::PathBuf;
use tauri::{App, AppHandle, Builder, Manager, RunEvent, Wry};
use vault_protocol::Language;

/// Builds and runs the application.
#[expect(clippy::too_many_lines, reason = "one line per command")]
pub fn run() {
    // The process may be the swap helper of an update: it has no window and must run before
    // anything else, also before the single-instance plugin hands it over to the running app.
    if let Some(exit_code) =
        tauri_plugin_self_update::helper::run_if_requested(&updates::identity())
    {
        std::process::exit(exit_code);
    }
    let context = tauri::generate_context!();
    // Before the first window exists, so that the desktop matches it to the menu entry.
    tauri_plugin_self_install::set_app_id(&context.config().identifier);
    with_plugins(Builder::default())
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
            commands::accounts::account_offers,
            commands::accounts::overview,
            commands::accounts::account_view,
            commands::accounts::add_account,
            commands::accounts::delete_account,
            commands::accounts::set_account_owners,
            commands::accounts::set_live_quotes,
            commands::accounts::add_profile,
            commands::accounts::update_profile,
            commands::accounts::delete_profile,
            commands::transactions::transactions,
            commands::transactions::review_inbox,
            commands::transactions::transaction_details,
            commands::transactions::propose_category,
            commands::transactions::apply_to_one,
            commands::transactions::apply_and_learn,
            commands::transactions::count_keyword_matches,
            commands::transactions::dismiss_suggestion,
            commands::transactions::assign_category,
            commands::transactions::undo_assignment,
            commands::transactions::export_transactions,
            commands::transactions::classify_account,
            commands::imports::review_import,
            commands::imports::commit_import,
            commands::imports::delete_import,
            commands::depot::depot_snapshot,
            commands::depot::refresh_quotes,
            commands::dashboard::dashboard,
            commands::dashboard::spending_details,
            commands::dashboard::series_candidates,
            commands::dashboard::rename_series,
            commands::dashboard::set_series_hidden,
            commands::dashboard::reset_series,
            commands::dashboard::add_manual_series,
            commands::dashboard::update_manual_series,
            commands::dashboard::delete_manual_series,
            commands::categories::managed_categories,
            commands::categories::add_category,
            commands::categories::update_category,
            commands::categories::delete_category,
            commands::categories::set_category_enabled,
            commands::classification::rules_view,
            commands::classification::rules_without_counts,
            commands::classification::add_rule,
            commands::classification::update_rule,
            commands::classification::delete_rule,
            commands::classification::restore_rule,
            commands::classification::test_rule,
            commands::classification::explain,
            commands::classification::rerun_counts,
            commands::classification::rerun_classification,
            commands::classification::classifier_settings,
            commands::classification::save_classifier_settings,
            commands::classification::embedding_available,
            commands::files::choose_statements,
            commands::files::choose_export_target,
            updates::open_repository,
        ])
        .build(context)
        .unwrap_or_else(|error| panic!("error while starting Project Vault: {error}"))
        .run(|app, event| {
            if let RunEvent::Exit = event {
                quitting(app);
            }
        });
}

/// The app ends, by whatever way: the menu, the last window or an update to install.
fn quitting(app: &AppHandle) {
    // Absent if the app already failed to start.
    if let Some(state) = app.try_state::<AppState>() {
        vault::close_at_exit(&state);
    }
}

/// Adds the plugins, which are used from Rust only. Those with commands for the page follow in
/// [`setup`]; the updater needs the settings folder.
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

/// Puts the menu bar into the app's language; only macOS has one.
pub(crate) fn apply_menu(app: &AppHandle, language: Language) {
    #[cfg(target_os = "macos")]
    menu::apply(app, language);
    #[cfg(not(target_os = "macos"))]
    let _ = (app, language);
}

fn setup(app: &mut App) -> Result<(), Box<dyn std::error::Error>> {
    // UI tests: no dock icon and no focus taken (see `ui_bridge`).
    #[cfg(all(feature = "ui-bridge", target_os = "macos"))]
    app.set_activation_policy(tauri::ActivationPolicy::Accessory);
    let folder = settings_folder(app)?;
    updates::add_updater(app.handle(), &folder)?;
    app.handle().plugin(self_install::plugin())?;
    let state = AppState::new(SettingsStore::load(folder));
    vault::reopen_last(&state);
    let settings = state.settings();
    preferences::apply_theme(app.handle(), settings.theme);
    #[cfg(target_os = "macos")]
    menu::listen(app.handle());
    apply_menu(app.handle(), settings.language);
    if state.engine().is_ok() {
        vault::warm_up(app.handle(), state.embedder());
    }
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
        let (own, foreign): (Vec<&str>, Vec<&str>) = capability["permissions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|permission| permission.as_str().unwrap())
            .partition(|permission| permission.starts_with("allow-"));
        let granted: BTreeSet<String> = own
            .iter()
            .map(|permission| permission["allow-".len()..].replace('-', "_"))
            .collect();
        assert_eq!(handler, granted);
        // All the page takes from Tauri and the plugins: events, the updater's status and
        // commands, and those of the installer.
        assert_eq!(
            foreign,
            [
                "core:event:allow-listen",
                "core:event:allow-unlisten",
                "self-update:default",
                "self-install:default"
            ]
        );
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
