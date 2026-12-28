//! Choosing, creating, opening and closing the vault file. A thin layer over `vault-store`.

use crate::error::{CommandResult, vault_error};
use crate::state::AppState;
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, State};
use tauri_plugin_dialog::{DialogExt, FilePath};
use vault_store::{StoreError, Vault};

const EXTENSION: &str = "pvault";
const BASE_CURRENCY: &str = "EUR";

/// The open vault as the UI shows it.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub(crate) struct OpenVault {
    path: PathBuf,
    /// The file name with its extension.
    name: String,
}

impl OpenVault {
    fn new(path: &Path) -> Self {
        Self {
            path: path.to_owned(),
            name: file_name(path),
        }
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map_or_default(|name| name.to_string_lossy().into_owned())
}

/// Asks where to create a vault; None if the user cancels.
#[tauri::command(async)]
pub(crate) fn choose_new_vault(app: AppHandle, title: String) -> Option<PathBuf> {
    app.dialog()
        .file()
        .set_title(title)
        .add_filter("Project Vault", &[EXTENSION])
        .set_file_name(format!("household.{EXTENSION}"))
        .blocking_save_file()
        .and_then(local_path)
        .map(with_extension)
}

/// Asks which vault to open; None if the user cancels.
#[tauri::command(async)]
pub(crate) fn choose_vault(app: AppHandle, title: String) -> Option<PathBuf> {
    app.dialog()
        .file()
        .set_title(title)
        .add_filter("Project Vault", &[EXTENSION])
        .blocking_pick_file()
        .and_then(local_path)
}

fn local_path(file: FilePath) -> Option<PathBuf> {
    file.into_path().ok()
}

fn with_extension(path: PathBuf) -> PathBuf {
    if path.extension().is_some_and(|found| found == EXTENSION) {
        return path;
    }
    let mut name = path.into_os_string();
    name.push(".");
    name.push(EXTENSION);
    PathBuf::from(name)
}

/// Creates a vault at `path` and opens it. An existing vault there is opened, never replaced.
#[tauri::command(async)]
pub(crate) fn create_vault(state: State<'_, AppState>, path: PathBuf) -> CommandResult<OpenVault> {
    open_with(&state, &path, |path| {
        match Vault::create(path, BASE_CURRENCY) {
            Err(StoreError::AlreadyExists) => Vault::open(path),
            other => other,
        }
    })
}

#[tauri::command(async)]
pub(crate) fn open_vault(state: State<'_, AppState>, path: PathBuf) -> CommandResult<OpenVault> {
    open_with(&state, &path, Vault::open)
}

fn open_with(
    state: &AppState,
    path: &Path,
    open: impl FnOnce(&Path) -> Result<Vault, StoreError>,
) -> CommandResult<OpenVault> {
    let mut current = state.vault();
    let vault = open(path).map_err(|error| vault_error(&error, file_name(path)))?;
    let opened = OpenVault::new(vault.path());
    // A vault that opened is worth more than remembering it.
    let _ = state.update_settings(|settings| settings.vault_opened(&opened.path));
    *current = Some(vault);
    Ok(opened)
}

/// Closes the vault; the next start shows the picker.
#[tauri::command(async)]
pub(crate) fn close_vault(state: State<'_, AppState>) -> CommandResult<()> {
    let Some(vault) = state.vault().take() else {
        return Ok(());
    };
    let name = file_name(vault.path());
    vault.close().map_err(|error| vault_error(&error, name))?;
    state.update_settings(|settings| settings.last_vault = None)
}

/// The open vault, if any.
#[tauri::command(async)]
pub(crate) fn vault_status(state: State<'_, AppState>) -> Option<OpenVault> {
    state
        .vault()
        .as_ref()
        .map(|vault| OpenVault::new(vault.path()))
}

/// Opens the vault that was open when the app quit. If that fails, the picker shows instead.
pub(crate) fn reopen_last(state: &AppState) {
    if let Some(path) = state.settings().last_vault {
        let _ = open_with(state, &path, Vault::open);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::SettingsStore;
    use vault_protocol::CommandError;

    fn state(folder: &Path) -> AppState {
        AppState::new(SettingsStore::load(folder.join("settings")))
    }

    #[test]
    fn the_vault_open_at_exit_is_opened_again() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("household.pvault");
        let before = state(folder.path());
        let opened = open_with(&before, &path, |path| Vault::create(path, BASE_CURRENCY)).unwrap();
        assert_eq!(opened.name, "household.pvault");
        drop(before);
        let after = state(folder.path());
        reopen_last(&after);
        assert!(after.vault().is_some());
        assert_eq!(after.settings().recent_vaults, [opened.path]);
    }

    #[test]
    fn a_failed_open_keeps_the_open_vault() {
        let folder = tempfile::tempdir().unwrap();
        let state = state(folder.path());
        let path = folder.path().join("first.pvault");
        open_with(&state, &path, |path| Vault::create(path, BASE_CURRENCY)).unwrap();
        let missing = open_with(&state, &folder.path().join("missing.pvault"), Vault::open);
        assert_eq!(
            missing,
            Err(CommandError::VaultNotFound {
                name: "missing.pvault".to_owned()
            })
        );
        assert!(state.vault().is_some());
    }

    #[test]
    fn a_typed_name_gets_the_extension() {
        for (typed, expected) in [
            ("/a/home", "/a/home.pvault"),
            ("/a/home.pvault", "/a/home.pvault"),
            ("/a/home.2026", "/a/home.2026.pvault"),
        ] {
            assert_eq!(with_extension(typed.into()), PathBuf::from(expected));
        }
    }
}
