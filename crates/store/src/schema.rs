//! The frozen file format, shared with app versions up to 0.5: creating it and repairing older files.

use rusqlite::Connection;

use crate::StoreError;

const CORE_TABLES: &str = include_str!("schema/core.sql");
const AUXILIARY_TABLES: &str = include_str!("schema/auxiliary.sql");

/// Tables every vault has had since the first version. A file that lacks one is not a vault.
const REQUIRED_TABLES: [&str; 9] = [
    "vaultMeta",
    "profile",
    "account",
    "accountOwner",
    "category",
    "categoryRule",
    "importBatch",
    "txn",
    "holding",
];

/// Columns that vaults of older app versions lack: table, column, definition.
const ADDED_COLUMNS: [(&str, &str, &str); 3] = [
    ("category", "enabled", "INTEGER NOT NULL DEFAULT 1"),
    ("account", "liveQuotes", "INTEGER NOT NULL DEFAULT 0"),
    ("holding", "quoteAt", "INTEGER"),
];

/// Repairs every reference that a declared foreign key covers, because app versions up to 0.5
/// never enforced them:
/// - Rows of a vanished account are deleted: nothing can show them any more.
/// - Ownerships of a vanished profile are deleted, as `ON DELETE CASCADE` would have done.
/// - The parent of a category is cleared if it vanished, as `ON DELETE SET NULL` would have done.
///
/// Category and import batch ids in `txn`, `holding`, `categoryRule`, `recurringManual` and
/// `ruleSuppression` have no foreign key, so a dangling one breaks nothing. They stay as they
/// are: a built-in category may be seeded again later, and a suppression outlives its rule.
const REPAIR_REFERENCES: &str = "
    DELETE FROM txn WHERE accountId NOT IN (SELECT id FROM account);
    DELETE FROM holding WHERE accountId NOT IN (SELECT id FROM account);
    DELETE FROM importBatch WHERE accountId NOT IN (SELECT id FROM account);
    DELETE FROM accountOwner WHERE accountId NOT IN (SELECT id FROM account);
    DELETE FROM accountOwner WHERE profileId NOT IN (SELECT id FROM profile);
    UPDATE category SET parentId = NULL WHERE parentId NOT IN (SELECT id FROM category);
";

pub(crate) fn create_tables(connection: &Connection) -> Result<(), StoreError> {
    connection.execute_batch(CORE_TABLES)?;
    connection.execute_batch(AUXILIARY_TABLES)?;
    Ok(())
}

/// Fails unless the file has the tables of a vault. Only reads.
pub(crate) fn require_vault(connection: &Connection) -> Result<(), StoreError> {
    let mut statement = connection
        .prepare("SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?)")?;
    for table in REQUIRED_TABLES {
        if !statement.query_row([table], |row| row.get::<_, bool>(0))? {
            return Err(StoreError::NotAVault);
        }
    }
    Ok(())
}

/// Adds what older app versions did not write yet and repairs dangling references.
pub(crate) fn upgrade(connection: &Connection) -> Result<(), StoreError> {
    connection.execute_batch(AUXILIARY_TABLES)?;
    for (table, column, definition) in ADDED_COLUMNS {
        if !connection.column_exists(None, table, column)? {
            connection.execute_batch(&format!(
                "ALTER TABLE {table} ADD COLUMN {column} {definition}"
            ))?;
        }
    }
    connection.execute_batch(REPAIR_REFERENCES)?;
    Ok(())
}
