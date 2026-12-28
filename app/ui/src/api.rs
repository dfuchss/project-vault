//! The commands of the backend and the types they take and return (`app/src-tauri/src`). To add
//! one, list it in the [`commands!`] block below; its Rust signature is the call.

use crate::i18n::Language;
use crate::tauri::commands;
use serde::{Deserialize, Serialize};
use vault_protocol::CommandError;

/// Why a call failed, worded by [`call_error`](crate::i18n::errors::call_error).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallError {
    /// The command says why.
    Command(CommandError),
    /// The call itself failed, which is a mistake in the app.
    Unexpected(String),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

/// An onboarding hint the user can close for good.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Hint {
    Profiles,
    Accounts,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub theme: Theme,
    pub language: Language,
    pub dismissed_hints: Vec<Hint>,
    pub recent_vaults: Vec<RecentVault>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct RecentVault {
    pub path: String,
    pub name: String,
    pub folder: String,
    pub exists: bool,
}

/// The open vault; `name` is its file name.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct OpenVault {
    pub path: String,
    pub name: String,
}

commands! {
    pub(crate) fn settings() -> Settings;
    pub(crate) fn set_theme(theme: Theme) -> ();
    pub(crate) fn set_language(language: Language) -> ();
    pub(crate) fn dismiss_hint(hint: Hint) -> ();
    pub(crate) fn forget_recent_vault(path: String) -> Settings;

    /// Asks where to create a vault; None if the user cancels.
    pub(crate) fn choose_new_vault(title: &str) -> Option<String>;
    /// Asks which vault to open; None if the user cancels.
    pub(crate) fn choose_vault(title: &str) -> Option<String>;
    pub(crate) fn create_vault(path: String) -> OpenVault;
    pub(crate) fn open_vault(path: String) -> OpenVault;
    pub(crate) fn close_vault() -> ();
    pub(crate) fn vault_status() -> Option<OpenVault>;
}
