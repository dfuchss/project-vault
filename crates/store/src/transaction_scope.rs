//! Database transactions that may be nested.

use rusqlite::Connection;

use crate::{StoreError, Vault};

/// An open transaction, or a savepoint inside one. Rolls back when dropped without a commit, so
/// also on a panic.
struct TransactionScope<'c> {
    connection: &'c Connection,
    nested: bool,
    committed: bool,
}

impl<'c> TransactionScope<'c> {
    fn begin(connection: &'c Connection) -> Result<Self, StoreError> {
        let nested = !connection.is_autocommit();
        connection.execute_batch(if nested { "SAVEPOINT nested" } else { "BEGIN" })?;
        Ok(Self {
            connection,
            nested,
            committed: false,
        })
    }

    fn commit(mut self) -> Result<(), StoreError> {
        self.connection.execute_batch(if self.nested {
            "RELEASE nested"
        } else {
            "COMMIT"
        })?;
        self.committed = true;
        Ok(())
    }
}

impl Drop for TransactionScope<'_> {
    fn drop(&mut self) {
        if !self.committed {
            // Fails only if SQLite has already rolled back by itself, e.g. on a full disk.
            let _ = self.connection.execute_batch(if self.nested {
                "ROLLBACK TO nested; RELEASE nested"
            } else {
                "ROLLBACK"
            });
        }
    }
}

pub(crate) fn in_transaction<T, E: From<StoreError>>(
    connection: &Connection,
    body: impl FnOnce() -> Result<T, E>,
) -> Result<T, E> {
    let scope = TransactionScope::begin(connection)?;
    let result = body()?;
    scope.commit()?;
    Ok(result)
}

impl Vault {
    /// Runs `body` as one database transaction: if it fails, none of its writes remain.
    ///
    /// Every method of the vault may be called inside, and calls may be nested. An inner call that
    /// fails takes back only its own writes, so `body` may handle the error and go on. Keep slow
    /// work that writes nothing outside.
    pub fn in_transaction<T, E: From<StoreError>>(
        &self,
        body: impl FnOnce() -> Result<T, E>,
    ) -> Result<T, E> {
        in_transaction(&self.connection, body)
    }
}
