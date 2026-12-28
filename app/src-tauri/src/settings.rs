//! What the app remembers on this machine: theme, language, dismissed hints and which vaults were
//! opened. Never vault content. Stored as `settings.json` in the folder the Kotlin app used; its
//! `prefs.properties` and `recent.txt` are imported once and left in place.

mod legacy;

use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

const FILE_NAME: &str = "settings.json";
const MAX_RECENT_VAULTS: usize = 10;

/// Names the folder to use instead of the platform's; honoured by debug builds only.
pub(crate) const FOLDER_VARIABLE: &str = "PROJECT_VAULT_CONFIG_DIR";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Language {
    #[default]
    En,
    De,
}

/// An onboarding hint the user can close for good.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Hint {
    Profiles,
    Accounts,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Settings {
    pub theme: Theme,
    pub language: Language,
    pub dismissed_hints: Vec<Hint>,
    /// The vault to open again at the next start; none after the user closed it.
    pub last_vault: Option<PathBuf>,
    /// Newest first.
    pub recent_vaults: Vec<PathBuf>,
}

impl Settings {
    pub(crate) fn dismiss_hint(&mut self, hint: Hint) {
        if !self.dismissed_hints.contains(&hint) {
            self.dismissed_hints.push(hint);
        }
    }

    /// Records `vault` as open now: first in the list and opened again at the next start.
    pub(crate) fn vault_opened(&mut self, vault: &Path) {
        self.forget_vault(vault);
        self.recent_vaults.insert(0, vault.to_owned());
        self.recent_vaults.truncate(MAX_RECENT_VAULTS);
        self.last_vault = Some(vault.to_owned());
    }

    pub(crate) fn forget_vault(&mut self, vault: &Path) {
        self.recent_vaults.retain(|recent| recent != vault);
    }
}

/// The settings and the folder they are stored in.
#[derive(Debug)]
pub(crate) struct SettingsStore {
    folder: PathBuf,
    settings: Settings,
}

impl SettingsStore {
    /// Reads the settings from `folder`, or imports those of the Kotlin app at the first start.
    /// Losing them is no reason not to start, so anything unreadable means the defaults.
    pub(crate) fn load(folder: PathBuf) -> Self {
        let file = folder.join(FILE_NAME);
        let settings = match fs::read(&file) {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_else(|_| {
                // Kept for a look at it; the next change writes a new file.
                let _ = fs::rename(&file, folder.join("settings.broken.json"));
                Settings::default()
            }),
            Err(error) if error.kind() == io::ErrorKind::NotFound => legacy::import(&folder),
            Err(_) => Settings::default(),
        };
        Self { folder, settings }
    }

    pub(crate) fn get(&self) -> &Settings {
        &self.settings
    }

    /// Applies `change` and saves it; if saving fails, nothing changes.
    pub(crate) fn update(&mut self, change: impl FnOnce(&mut Settings)) -> io::Result<()> {
        let mut changed = self.settings.clone();
        change(&mut changed);
        self.write(&changed)?;
        self.settings = changed;
        Ok(())
    }

    /// Writes a new file and moves it over the old one, so a crash never leaves half a file.
    fn write(&self, settings: &Settings) -> io::Result<()> {
        fs::create_dir_all(&self.folder)?;
        let mut file = tempfile::NamedTempFile::new_in(&self.folder)?;
        serde_json::to_writer_pretty(&mut file, settings)?;
        file.flush()?;
        file.as_file().sync_all()?;
        file.persist(self.folder.join(FILE_NAME))?;
        Ok(())
    }
}

/// The settings folder below the platform's configuration folder: the one of the Kotlin app, or
/// one of its own for a debug build, which must never touch the user's real settings.
pub(crate) fn folder_in(
    config_dir: &Path,
    debug_build: bool,
    override_folder: Option<PathBuf>,
) -> PathBuf {
    let name = if cfg!(any(target_os = "macos", windows)) {
        "ProjectVault"
    } else {
        "project-vault"
    };
    if !debug_build {
        return config_dir.join(name);
    }
    override_folder.unwrap_or_else(|| config_dir.join(format!("{name}-dev")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn settings_survive_a_restart() {
        let folder = tempfile::tempdir().unwrap();
        let nested = folder.path().join("not/there/yet");
        let mut store = SettingsStore::load(nested.clone());
        assert_eq!(store.get(), &Settings::default());
        store
            .update(|settings| {
                settings.theme = Theme::Dark;
                settings.language = Language::De;
                settings.dismiss_hint(Hint::Accounts);
                settings.dismiss_hint(Hint::Accounts);
                settings.vault_opened(Path::new("/vaults/Haushalt ä.pvault"));
            })
            .unwrap();
        let reloaded = SettingsStore::load(nested.clone());
        assert_eq!(reloaded.get(), store.get());
        assert_eq!(reloaded.get().dismissed_hints, [Hint::Accounts]);
        let files = fs::read_dir(nested).unwrap().count();
        assert_eq!(files, 1, "no temporary file is left");
    }

    #[test]
    fn a_change_that_cannot_be_saved_is_not_made() {
        let folder = tempfile::tempdir().unwrap();
        let blocked = folder.path().join("file");
        fs::write(&blocked, "").unwrap();
        let mut store = SettingsStore::load(blocked);
        assert!(
            store
                .update(|settings| settings.theme = Theme::Dark)
                .is_err()
        );
        assert_eq!(store.get().theme, Theme::System);
    }

    #[test]
    fn a_broken_file_is_set_aside() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join(FILE_NAME), "{ not json").unwrap();
        let store = SettingsStore::load(folder.path().to_owned());
        assert_eq!(store.get(), &Settings::default());
        assert!(folder.path().join("settings.broken.json").exists());
    }

    #[test]
    fn recent_vaults_are_unique_newest_first_and_capped() {
        let mut settings = Settings::default();
        for index in 0..12 {
            settings.vault_opened(&PathBuf::from(format!("/{index}.pvault")));
        }
        settings.vault_opened(Path::new("/5.pvault"));
        assert_eq!(settings.recent_vaults.len(), MAX_RECENT_VAULTS);
        assert_eq!(
            settings.recent_vaults[..3],
            paths(&["/5.pvault", "/11.pvault", "/10.pvault"])
        );
        assert_eq!(settings.last_vault, Some(PathBuf::from("/5.pvault")));
        settings.forget_vault(Path::new("/5.pvault"));
        assert_eq!(settings.recent_vaults[0], PathBuf::from("/11.pvault"));
    }

    #[test]
    fn only_a_release_build_uses_the_real_folder() {
        let config = Path::new("/config");
        let real = folder_in(config, false, None);
        assert_eq!(real, folder_in(config, false, Some("/elsewhere".into())));
        assert_ne!(real, folder_in(config, true, None));
        assert_eq!(
            folder_in(config, true, Some("/elsewhere".into())),
            PathBuf::from("/elsewhere")
        );
    }
}
