//! Choosing, creating, opening and closing the vault file.

use crate::error::CommandResult;
use crate::state::AppState;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_dialog::{DialogExt, FilePath};
use vault_classification::Embedder;
use vault_engine::{Engine, EngineResult};
use vault_protocol::{EMBEDDER_EVENT, EmbedderStatus, OpenVault};

const EXTENSION: &str = "pvault";

/// How a vault is opened: [`Engine::open`] or [`Engine::create`].
type Opening = fn(&Path, Arc<dyn Embedder>) -> EngineResult<Engine>;

fn described(engine: &Engine) -> OpenVault {
    let path = engine.path();
    OpenVault {
        path: path.to_string_lossy().into_owned(),
        name: path
            .file_name()
            .map_or_default(|name| name.to_string_lossy().into_owned()),
        settings_error: None,
    }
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

pub(crate) fn local_path(file: FilePath) -> Option<PathBuf> {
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
pub(crate) fn create_vault(
    app: AppHandle,
    state: State<'_, AppState>,
    path: PathBuf,
) -> CommandResult<OpenVault> {
    let opened = open_with(&state, &path, Engine::create)?;
    warm_up(&app, state.embedder());
    Ok(opened)
}

#[tauri::command(async)]
pub(crate) fn open_vault(
    app: AppHandle,
    state: State<'_, AppState>,
    path: PathBuf,
) -> CommandResult<OpenVault> {
    let opened = open_with(&state, &path, Engine::open)?;
    warm_up(&app, state.embedder());
    Ok(opened)
}

/// A failure keeps the vault that was open before.
fn open_with(state: &AppState, path: &Path, open: Opening) -> CommandResult<OpenVault> {
    let _switching = state.switching();
    let engine = open(path, state.embedder())?;
    // The UI tests see the same day every time, the one of the demo vaults.
    #[cfg(feature = "ui-bridge")]
    let engine = engine.with_today(crate::demo::TODAY);
    let mut opened = described(&engine);
    // A vault that opened is worth more than remembering it.
    opened.settings_error = state
        .update_settings(|settings| settings.vault_opened(engine.path()))
        .err();
    state.replace_engine(Some(Arc::new(engine)));
    Ok(opened)
}

/// Loads the embedding model in the background, which takes seconds, and tells the UI.
pub(crate) fn warm_up(app: &AppHandle, embedder: Arc<dyn Embedder>) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let status = EmbedderStatus {
            available: embedder.available(),
        };
        // Without a window there is nobody to tell.
        let _ = app.emit_to(crate::window::MAIN_WINDOW, EMBEDDER_EVENT, status);
    });
}

/// Closes the vault; the next start shows the picker. Commands that still run finish first.
#[tauri::command(async)]
pub(crate) fn close_vault(state: State<'_, AppState>) -> CommandResult<()> {
    close(&state)
}

fn close(state: &AppState) -> CommandResult<()> {
    let _switching = state.switching();
    let Some(engine) = state.replace_engine(None) else {
        return Ok(());
    };
    let closed = close_engine(engine);
    state.update_settings(|settings| settings.last_vault = None)?;
    closed
}

/// A command that still works with the vault closes it when it is done.
fn close_engine(engine: Arc<Engine>) -> CommandResult<()> {
    Arc::into_inner(engine).map_or(Ok(()), Engine::close)
}

/// Closes the file when the app quits; the next start opens the vault again.
pub(crate) fn close_at_exit(state: &AppState) {
    if let Some(engine) = state.replace_engine(None) {
        // Every change is saved already, and there is no window left to report to.
        let _ = close_engine(engine);
    }
}

/// The open vault, if any.
#[tauri::command(async)]
pub(crate) fn vault_status(state: State<'_, AppState>) -> Option<OpenVault> {
    let mut opened = described(&*state.engine().ok()?);
    opened.settings_error = state.take_warning();
    Some(opened)
}

/// Opens the vault that was open when the app quit. If that fails, the picker shows instead.
pub(crate) fn reopen_last(state: &AppState) {
    if let Some(path) = state.settings().last_vault
        && let Ok(opened) = open_with(state, &path, Engine::open)
    {
        state.warn(opened.settings_error);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::SettingsStore;
    use std::fs;
    use vault_protocol::CommandError;

    fn state(folder: &Path) -> AppState {
        AppState::new(SettingsStore::load(folder.join("settings")))
    }

    #[test]
    fn the_vault_open_at_exit_is_opened_again() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("household.pvault");
        let before = state(folder.path());
        let opened = open_with(&before, &path, Engine::create).unwrap();
        assert_eq!(opened.name, "household.pvault");
        close_at_exit(&before);
        assert!(before.engine().is_err());
        let after = state(folder.path());
        reopen_last(&after);
        assert!(after.engine().is_ok());
        assert_eq!(after.settings().recent_vaults, [PathBuf::from(opened.path)]);
    }

    #[test]
    fn a_failed_open_keeps_the_open_vault() {
        let folder = tempfile::tempdir().unwrap();
        let state = state(folder.path());
        let path = folder.path().join("first.pvault");
        open_with(&state, &path, Engine::create).unwrap();
        let missing = open_with(&state, &folder.path().join("missing.pvault"), Engine::open);
        assert_eq!(
            missing,
            Err(CommandError::VaultNotFound {
                name: "missing.pvault".to_owned()
            })
        );
        assert!(state.engine().is_ok());
    }

    #[test]
    fn a_vault_that_cannot_be_remembered_opens_with_a_warning() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("settings"), "a file, not a folder").unwrap();
        let state = state(folder.path());
        let path = folder.path().join("household.pvault");
        let opened = open_with(&state, &path, Engine::create).unwrap();
        assert!(matches!(
            opened.settings_error,
            Some(CommandError::SettingsNotSaved { .. })
        ));
        assert!(state.engine().is_ok());
    }

    #[test]
    fn a_vault_in_use_closes_when_the_last_command_is_done() {
        let folder = tempfile::tempdir().unwrap();
        let state = state(folder.path());
        let path = folder.path().join("household.pvault");
        open_with(&state, &path, Engine::create).unwrap();
        let running = state.engine().unwrap();
        close(&state).unwrap();
        assert!(matches!(state.engine(), Err(CommandError::NoVaultOpen)));
        assert!(running.overview().is_ok());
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
