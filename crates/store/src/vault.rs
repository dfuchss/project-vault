use std::{
    fs::{self, OpenOptions},
    io::ErrorKind,
    path::{Path, PathBuf},
};

use jiff::Timestamp;
use rusqlite::{Connection, OpenFlags, OptionalExtension, Params, Row};
use uuid::Uuid;

use crate::{StoreError, schema, transaction_scope::in_transaction};

const SCHEMA_VERSION: i64 = 1;

/// An open vault: one portable SQLite file with all data of a household.
///
/// Dropping it closes the file. It may move between threads, but only one may use it at a time.
#[derive(Debug)]
pub struct Vault {
    pub(crate) connection: Connection,
    path: PathBuf,
}

/// The description a vault file carries of itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VaultMeta {
    pub schema_version: i64,
    /// The app version that created the file.
    pub app_version: String,
    pub base_currency: String,
    /// Milliseconds since 1970, like every timestamp in a vault.
    pub created_at: i64,
    pub modified_at: i64,
}

impl Vault {
    /// Creates a vault file and its missing parent folders. Fails if the file already exists.
    pub fn create(path: &Path, base_currency: &str) -> Result<Self, StoreError> {
        let path = std::path::absolute(path)?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        // Claims the path atomically; SQLite accepts an empty file as a new database.
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|error| match error.kind() {
                ErrorKind::AlreadyExists => StoreError::AlreadyExists,
                _ => StoreError::File(error),
            })?;
        Self::initialize(&path, base_currency).inspect_err(|_| {
            // Best effort: the original error matters more than a leftover empty file.
            let _ = fs::remove_file(&path);
        })
    }

    /// Opens an existing vault file, adds what older app versions did not write yet and removes
    /// dangling references. A file that is not a vault is refused and left unchanged.
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        let path = std::path::absolute(path)?;
        if !path.try_exists()? {
            return Err(StoreError::NotFound);
        }
        let connection = connect(&path)?;
        schema::require_vault(&connection)?;
        in_transaction(&connection, || schema::upgrade(&connection))?;
        connection.pragma_update(None, "foreign_keys", true)?;
        Ok(Self { connection, path })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Closes the file and reports a failure, which dropping the vault would hide.
    pub fn close(self) -> Result<(), StoreError> {
        self.connection.close().map_err(|(_, error)| error.into())
    }

    pub fn meta(&self) -> Result<Option<VaultMeta>, StoreError> {
        self.query_optional("SELECT * FROM vaultMeta WHERE id = 1", [], |row| {
            Ok(VaultMeta {
                schema_version: row.get("schemaVersion")?,
                app_version: row.get("appVersion")?,
                base_currency: row.get("baseCurrency")?,
                created_at: row.get("createdAt")?,
                modified_at: row.get("modifiedAt")?,
            })
        })
    }

    fn initialize(path: &Path, base_currency: &str) -> Result<Self, StoreError> {
        let connection = connect(path)?;
        let now = now();
        in_transaction(&connection, || {
            schema::create_tables(&connection)?;
            connection.execute(
                "INSERT INTO vaultMeta(id, schemaVersion, appVersion, baseCurrency, createdAt, modifiedAt)
                 VALUES (1, ?, ?, ?, ?, ?)",
                (SCHEMA_VERSION, env!("CARGO_PKG_VERSION"), base_currency, now, now),
            )?;
            Ok::<_, StoreError>(())
        })?;
        connection.pragma_update(None, "foreign_keys", true)?;
        Ok(Self {
            connection,
            path: path.to_owned(),
        })
    }

    pub(crate) fn execute(&self, sql: &str, params: impl Params) -> Result<usize, StoreError> {
        Ok(self.connection.prepare_cached(sql)?.execute(params)?)
    }

    pub(crate) fn query<T>(
        &self,
        sql: &str,
        params: impl Params,
        read: impl FnMut(&Row<'_>) -> Result<T, StoreError>,
    ) -> Result<Vec<T>, StoreError> {
        self.connection
            .prepare_cached(sql)?
            .query_and_then(params, read)?
            .collect()
    }

    pub(crate) fn query_optional<T>(
        &self,
        sql: &str,
        params: impl Params,
        read: impl FnOnce(&Row<'_>) -> Result<T, StoreError>,
    ) -> Result<Option<T>, StoreError> {
        let mut statement = self.connection.prepare_cached(sql)?;
        let mut rows = statement.query(params)?;
        rows.next()?.map(read).transpose()
    }

    /// The single number that a query for one account or category returns.
    pub(crate) fn query_number(&self, sql: &str, id: &str) -> Result<i64, StoreError> {
        let number = self
            .connection
            .prepare_cached(sql)?
            .query_row([id], |row| row.get(0))
            .optional()?;
        Ok(number.unwrap_or_default())
    }
}

/// Foreign keys start switched off, so that dangling references can be repaired first.
fn connect(path: &Path) -> Result<Connection, StoreError> {
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let connection = Connection::open_with_flags(path, flags)?;
    connection.pragma_update(None, "foreign_keys", false)?;
    Ok(connection)
}

pub(crate) fn new_id() -> String {
    Uuid::new_v4().to_string()
}

pub(crate) fn now() -> i64 {
    Timestamp::now().as_millisecond()
}
