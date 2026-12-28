//! What the frame around the screens needs: the machine-local settings and the open vault.

use serde::{Deserialize, Serialize};

use crate::CommandError;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    En,
    De,
}

impl Language {
    /// The language tag, for the `lang` attribute of the page.
    pub const fn tag(self) -> &'static str {
        self.pick("en", "de")
    }

    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::En => Self::De,
            Self::De => Self::En,
        }
    }

    /// The text of this language.
    pub const fn pick(self, english: &'static str, german: &'static str) -> &'static str {
        match self {
            Self::En => english,
            Self::De => german,
        }
    }
}

/// An onboarding hint the user can close for good.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Hint {
    Profiles,
    Accounts,
}

/// The settings as the UI shows them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub theme: Theme,
    pub language: Language,
    pub dismissed_hints: Vec<Hint>,
    /// Newest first.
    pub recent_vaults: Vec<RecentVault>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentVault {
    pub path: String,
    /// The file name without its extension.
    pub name: String,
    pub folder: String,
    pub exists: bool,
}

/// The open vault.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenVault {
    pub path: String,
    /// The file name with its extension.
    pub name: String,
    /// The vault is open, but it could not be remembered. Told once.
    pub settings_error: Option<CommandError>,
}
