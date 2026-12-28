//! The commands behind the machine-local settings ([`crate::settings`]).

use crate::error::CommandResult;
use crate::settings::{Hint, Language, Settings, Theme};
use crate::state::AppState;
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, State};

/// The settings as the UI shows them.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SettingsView {
    theme: Theme,
    language: Language,
    dismissed_hints: Vec<Hint>,
    recent_vaults: Vec<RecentVault>,
}

#[derive(Debug, Serialize)]
pub(crate) struct RecentVault {
    path: PathBuf,
    /// The file name without its extension.
    name: String,
    folder: String,
    exists: bool,
}

impl RecentVault {
    fn new(path: &Path) -> Self {
        Self {
            path: path.to_owned(),
            name: path
                .file_stem()
                .map_or_default(|name| name.to_string_lossy().into_owned()),
            folder: path
                .parent()
                .map_or_default(|folder| folder.display().to_string()),
            exists: path.exists(),
        }
    }
}

impl From<Settings> for SettingsView {
    fn from(settings: Settings) -> Self {
        Self {
            theme: settings.theme,
            language: settings.language,
            dismissed_hints: settings.dismissed_hints,
            recent_vaults: settings
                .recent_vaults
                .iter()
                .map(|path| RecentVault::new(path))
                .collect(),
        }
    }
}

// Asynchronous commands run off the main thread: looking at the recent vaults can wait for a
// sleeping disk or a network share.
#[tauri::command(async)]
pub(crate) fn settings(state: State<'_, AppState>) -> SettingsView {
    state.settings().into()
}

#[tauri::command(async)]
pub(crate) fn set_theme(
    app: AppHandle,
    state: State<'_, AppState>,
    theme: Theme,
) -> CommandResult<()> {
    state.update_settings(|settings| settings.theme = theme)?;
    apply_theme(&app, theme);
    Ok(())
}

/// Lets the title bar, the dialogs and the page's `prefers-color-scheme` follow `theme`.
pub(crate) fn apply_theme(app: &AppHandle, theme: Theme) {
    app.set_theme(match theme {
        Theme::System => None,
        Theme::Light => Some(tauri::Theme::Light),
        Theme::Dark => Some(tauri::Theme::Dark),
    });
}

#[tauri::command(async)]
pub(crate) fn set_language(state: State<'_, AppState>, language: Language) -> CommandResult<()> {
    state.update_settings(|settings| settings.language = language)
}

#[tauri::command(async)]
pub(crate) fn dismiss_hint(state: State<'_, AppState>, hint: Hint) -> CommandResult<()> {
    state.update_settings(|settings| settings.dismiss_hint(hint))
}

/// Takes the vault at `path` off the recent list; the file stays.
#[tauri::command(async)]
pub(crate) fn forget_recent_vault(
    state: State<'_, AppState>,
    path: PathBuf,
) -> CommandResult<SettingsView> {
    state.update_settings(|settings| settings.forget_vault(&path))?;
    Ok(state.settings().into())
}
