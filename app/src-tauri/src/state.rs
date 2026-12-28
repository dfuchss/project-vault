//! What the commands share.

use crate::error::CommandResult;
use crate::settings::{Settings, SettingsStore};
use std::sync::{Mutex, MutexGuard, PoisonError};
use vault_protocol::CommandError;
use vault_store::Vault;

pub(crate) struct AppState {
    settings: Mutex<SettingsStore>,
    vault: Mutex<Option<Vault>>,
}

impl AppState {
    pub(crate) fn new(settings: SettingsStore) -> Self {
        Self {
            settings: Mutex::new(settings),
            vault: Mutex::new(None),
        }
    }

    pub(crate) fn settings(&self) -> Settings {
        lock(&self.settings).get().clone()
    }

    pub(crate) fn update_settings(&self, change: impl FnOnce(&mut Settings)) -> CommandResult<()> {
        lock(&self.settings)
            .update(change)
            .map_err(|error| CommandError::SettingsNotSaved {
                detail: error.to_string(),
            })
    }

    pub(crate) fn vault(&self) -> MutexGuard<'_, Option<Vault>> {
        lock(&self.vault)
    }
}

/// A panic elsewhere leaves both values usable: each change replaces them as a whole.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
