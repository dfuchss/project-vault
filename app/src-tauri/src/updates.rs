//! Connects the self-update library to the app (docs/Releasing.md): who the app is, the repository
//! whose releases it installs and where the updater keeps its state. The app promises to reach the
//! network only when asked, so the updater checks by hand only. Release builds only: debug builds,
//! and with them the UI tests, have no updater (their UI shows an offline status), unless built
//! with the feature `update-testing`.

use crate::error::CommandResult;
use crate::window::MAIN_WINDOW;
use std::path::{Path, PathBuf};
use tauri::plugin::TauriPlugin;
use tauri::{AppHandle, Runtime};
use tauri_plugin_self_update::{AppIdentity, Builder, GitHubRepo};
use vault_protocol::CommandError;

/// Names a folder with a release to update from instead of GitHub. The library ignores it in
/// release builds unless its feature `dev-release-dir` is on, which only the feature
/// `update-testing` turns on: releases are unsigned and the folder brings its own checksums, so
/// whoever controls the environment of a shipped build could otherwise install anything.
const DEV_RELEASE_DIR_VARIABLE: &str = "PROJECT_VAULT_DEV_RELEASE_DIR";

/// The repository whose releases the app installs.
const REPOSITORY: (&str, &str) = ("dfuchss", "project-vault");

/// The macOS bundle identifier: the updater installs only a bundle that has it.
const BUNDLE_IDENTIFIER: &str = "org.fuchss.projectvault";

/// How the updater tells the app apart: the product name, the slug of the release files and of the
/// helper argument (`--project-vault-apply-update`), and the bundle identifier. The swap helper
/// needs it before the app starts.
pub(crate) fn identity() -> AppIdentity {
    AppIdentity::new("Project Vault", "project-vault").bundle_identifier(BUNDLE_IDENTIFIER)
}

/// Adds the updater to a build that has one.
pub(crate) fn add_updater(app: &AppHandle, settings_folder: &Path) -> tauri::Result<()> {
    if cfg!(debug_assertions) && !cfg!(feature = "update-testing") {
        return Ok(());
    }
    app.plugin(plugin(state_folder(
        settings_folder,
        cfg!(debug_assertions),
    )))
}

/// Where the updater keeps `updater.json` and its downloads: None is the app's data directory. A
/// debug build stays in its own settings folder, which never is the user's real one.
fn state_folder(settings_folder: &Path, debug_build: bool) -> Option<PathBuf> {
    debug_build.then(|| settings_folder.to_owned())
}

/// The updater. To install an update it quits with `AppHandle::exit` (the library's default),
/// which closes the vault like every other way to quit (see `quitting` in `lib.rs`).
fn plugin<R: Runtime>(state_folder: Option<PathBuf>) -> TauriPlugin<R> {
    let (owner, name) = REPOSITORY;
    let builder = Builder::new(identity(), GitHubRepo::new(owner, name))
        .manual_checks_only()
        .dev_release_dir(std::env::var_os(DEV_RELEASE_DIR_VARIABLE).map(PathBuf::from))
        .emit_to(MAIN_WINDOW);
    match state_folder {
        Some(folder) => builder.data_dir(folder),
        None => builder,
    }
    .build()
}

/// Shows the project's page on GitHub in the browser. The page cannot name another address.
#[tauri::command(async)]
pub(crate) fn open_repository() -> CommandResult<()> {
    let (owner, name) = REPOSITORY;
    tauri_plugin_opener::open_url(format!("https://github.com/{owner}/{name}"), None::<&str>)
        .map_err(|error| CommandError::BrowserNotOpened {
            detail: error.to_string(),
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    use tauri::ipc::{CallbackFn, InvokeBody};
    use tauri::test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder};
    use tauri::webview::InvokeRequest;
    use tauri::{WebviewWindow, WebviewWindowBuilder};

    #[test]
    fn the_identity_matches_the_bundle() {
        let config: Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let identity = identity();
        assert_eq!(config["productName"], identity.name());
        assert_eq!(config["identifier"], BUNDLE_IDENTIFIER);
        assert_eq!(identity.slug(), env!("CARGO_PKG_NAME"));
        assert_eq!(
            identity.apply_update_argument(),
            "--project-vault-apply-update"
        );
        let (owner, name) = REPOSITORY;
        assert_eq!(
            env!("CARGO_PKG_REPOSITORY"),
            format!("https://github.com/{owner}/{name}")
        );
    }

    #[test]
    fn a_debug_build_keeps_the_updater_out_of_the_real_folders() {
        let folder = Path::new("/settings");
        assert_eq!(state_folder(folder, true), Some(folder.to_owned()));
        assert_eq!(state_folder(folder, false), None);
    }

    /// Calls a command of the updater as the page does.
    fn call(window: &WebviewWindow<MockRuntime>, command: &str, arguments: Value) -> Value {
        let origin = if cfg!(windows) {
            "http://tauri.localhost"
        } else {
            "tauri://localhost"
        };
        let request = InvokeRequest {
            cmd: format!("plugin:self-update|{command}"),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: origin.parse().unwrap(),
            body: InvokeBody::Json(arguments),
            headers: tauri::http::HeaderMap::default(),
            invoke_key: INVOKE_KEY.to_owned(),
        };
        let answer = get_ipc_response(window, request).expect("the capability grants it");
        answer.deserialize().unwrap()
    }

    fn assert_only_manual_checks(window: &WebviewWindow<MockRuntime>) {
        let status = call(window, "get_status", json!({}));
        assert_eq!(status["state"], json!({ "type": "idle" }));
        assert_eq!(status["manual_checks_only"], true);
        assert_eq!(status["auto_check"], false);
    }

    /// With the app's real capabilities, the updater runs, has not checked and cannot be told to
    /// check by itself. That it then sends no request is covered by the library's own tests.
    #[test]
    fn the_updater_checks_only_when_asked() {
        let folder = tempfile::tempdir().unwrap();
        let app = mock_builder()
            .plugin(plugin(Some(folder.path().to_owned())))
            .build(tauri::generate_context!(test = true))
            .unwrap();
        let window = WebviewWindowBuilder::new(&app, MAIN_WINDOW, tauri::WebviewUrl::default())
            .build()
            .unwrap();
        assert_only_manual_checks(&window);
        let switch_on = json!({ "command": { "type": "set_auto_check", "enabled": true } });
        call(&window, "command", switch_on);
        assert_only_manual_checks(&window);
    }
}
