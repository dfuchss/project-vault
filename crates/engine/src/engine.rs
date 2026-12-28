use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use jiff::{ZonedDateTime, civil::Date};
use vault_classification::Embedder;
use vault_store::{StoreError, Vault};

use crate::{
    error::{EngineResult, StepResult, of_file},
    imports::PendingImport,
    seeding::ensure_seeded,
    vectors::Vectors,
};

const BASE_CURRENCY: &str = "EUR";

/// An open vault with everything the app can do with it.
///
/// Share it as `Arc<Engine>`: every method takes `&self` and locks the vault itself, only while it
/// reads or writes. Slow work (embedding, parsing files, fetching prices) runs without the lock, so
/// other commands go on meanwhile.
pub struct Engine {
    vault: Mutex<Vault>,
    path: PathBuf,
    pub(crate) vectors: Vectors,
    pub(crate) pending_import: Mutex<Option<PendingImport>>,
    fixed_today: Option<Date>,
}

impl Engine {
    /// Opens a vault and brings its built-in categories and rules up to date. The `embedder` may be
    /// shared by several vaults, so that its model is loaded once.
    pub fn open(path: &Path, embedder: Arc<dyn Embedder>) -> EngineResult<Self> {
        Self::start(path, Vault::open(path), embedder)
    }

    /// Creates a vault and opens it. An existing vault there is opened, never replaced.
    pub fn create(path: &Path, embedder: Arc<dyn Embedder>) -> EngineResult<Self> {
        let vault = match Vault::create(path, BASE_CURRENCY) {
            Err(StoreError::AlreadyExists) => Vault::open(path),
            other => other,
        };
        Self::start(path, vault, embedder)
    }

    fn start(
        path: &Path,
        vault: Result<Vault, StoreError>,
        embedder: Arc<dyn Embedder>,
    ) -> EngineResult<Self> {
        let vault = vault.map_err(|error| of_file(&error, file_name(path)))?;
        let engine = Self {
            path: vault.path().to_owned(),
            vault: Mutex::new(vault),
            vectors: Vectors::new(embedder),
            pending_import: Mutex::new(None),
            fixed_today: None,
        };
        engine.write(ensure_seeded)?;
        Ok(engine)
    }

    /// Takes `today` for the current date, for tests.
    #[must_use]
    pub fn with_today(mut self, today: Date) -> Self {
        self.fixed_today = Some(today);
        self
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Closes the file and reports a failure, which dropping the engine would hide.
    pub fn close(self) -> EngineResult<()> {
        let vault = self
            .vault
            .into_inner()
            .unwrap_or_else(PoisonError::into_inner);
        vault
            .close()
            .map_err(|error| of_file(&error, file_name(&self.path)))
    }

    pub(crate) fn today(&self) -> Date {
        self.fixed_today
            .unwrap_or_else(|| ZonedDateTime::now().date())
    }

    /// Runs `body` with the vault. Keep slow work outside.
    pub(crate) fn read<T>(&self, body: impl FnOnce(&Vault) -> StepResult<T>) -> EngineResult<T> {
        Ok(body(&lock(&self.vault))?)
    }

    /// Like [`read`](Self::read), but as one database transaction: either everything `body` writes
    /// is stored, or nothing.
    pub(crate) fn write<T>(&self, body: impl FnOnce(&Vault) -> StepResult<T>) -> EngineResult<T> {
        self.read(|vault| vault.in_transaction(|| body(vault)))
    }
}

/// A panic elsewhere leaves the values usable: the vault rolls its transaction back, and the others
/// are replaced as a whole.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(crate) fn file_name(path: &Path) -> String {
    path.file_name()
        .map_or_default(|name| name.to_string_lossy().into_owned())
}
