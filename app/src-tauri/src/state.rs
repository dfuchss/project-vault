//! What the commands share: the settings, the open vault and the embedding model.

use crate::error::CommandResult;
use crate::settings::{SettingsStore, StoredSettings};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use vault_classification::{BundledEmbedder, Embedder};
use vault_engine::Engine;
use vault_protocol::CommandError;

pub(crate) struct AppState {
    settings: Mutex<SettingsStore>,
    /// Commands clone the engine out and work without this lock, so a long one blocks nothing,
    /// and a vault closed meanwhile stays open until the last one is done.
    engine: Mutex<Option<Arc<Engine>>>,
    /// Held while a vault is opened or closed, so that these happen one after the other.
    switching: Mutex<()>,
    /// Why the vault opened at the start could not be remembered, until the UI has heard it.
    warning: Mutex<Option<CommandError>>,
    /// Shared by all vaults, so that the model is loaded once.
    embedder: Arc<dyn Embedder>,
}

impl AppState {
    pub(crate) fn new(settings: SettingsStore) -> Self {
        Self {
            settings: Mutex::new(settings),
            engine: Mutex::new(None),
            switching: Mutex::new(()),
            warning: Mutex::new(None),
            embedder: Arc::new(BundledEmbedder),
        }
    }

    pub(crate) fn settings(&self) -> StoredSettings {
        lock(&self.settings).get().clone()
    }

    pub(crate) fn update_settings(
        &self,
        change: impl FnOnce(&mut StoredSettings),
    ) -> CommandResult<()> {
        lock(&self.settings)
            .update(change)
            .map_err(|error| CommandError::SettingsNotSaved {
                detail: error.to_string(),
            })
    }

    /// The open vault.
    pub(crate) fn engine(&self) -> CommandResult<Arc<Engine>> {
        lock(&self.engine).clone().ok_or(CommandError::NoVaultOpen)
    }

    pub(crate) fn replace_engine(&self, engine: Option<Arc<Engine>>) -> Option<Arc<Engine>> {
        std::mem::replace(&mut *lock(&self.engine), engine)
    }

    pub(crate) fn switching(&self) -> MutexGuard<'_, ()> {
        lock(&self.switching)
    }

    pub(crate) fn embedder(&self) -> Arc<dyn Embedder> {
        Arc::clone(&self.embedder)
    }

    pub(crate) fn warn(&self, warning: Option<CommandError>) {
        *lock(&self.warning) = warning;
    }

    pub(crate) fn take_warning(&self) -> Option<CommandError> {
        lock(&self.warning).take()
    }
}

/// A panic elsewhere leaves the values usable: each change replaces them as a whole.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
