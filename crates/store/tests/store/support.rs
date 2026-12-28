use std::path::{Path, PathBuf};

use jiff::civil::date;
use rusqlite::{Connection, types::Value};
use tempfile::TempDir;
use vault_protocol::AccountType;
use vault_store::{BatchKind, NewAccount, NewHolding, NewImportBatch, NewTransaction, Vault};

/// A vault in a temporary folder that is deleted with it.
pub(crate) struct TestVault {
    folder: TempDir,
    pub(crate) vault: Vault,
}

impl TestVault {
    pub(crate) fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let vault = Vault::create(&vault_path(&folder), "EUR").unwrap();
        Self { folder, vault }
    }

    /// Closes the vault, runs `change` on the raw file and opens it again.
    pub(crate) fn reopen_after(self, change: &str) -> Self {
        self.vault.close().unwrap();
        let path = vault_path(&self.folder);
        raw_connection(&path).execute_batch(change).unwrap();
        Self {
            vault: Vault::open(&path).unwrap(),
            folder: self.folder,
        }
    }

    pub(crate) fn reopen(self) -> Self {
        self.reopen_after("")
    }

    pub(crate) fn raw(&self) -> Connection {
        raw_connection(self.vault.path())
    }
}

pub(crate) fn vault_path(folder: &TempDir) -> PathBuf {
    folder.path().join("v.pvault")
}

/// A connection without the rules of the crate, and without foreign keys like app versions up
/// to 0.5.
pub(crate) fn raw_connection(path: &Path) -> Connection {
    let connection = Connection::open(path).unwrap();
    connection
        .pragma_update(None, "foreign_keys", false)
        .unwrap();
    connection
}

/// Every row of a query, for comparing results as a whole.
pub(crate) fn rows(connection: &Connection, query: &str) -> Vec<Vec<Value>> {
    let mut statement = connection.prepare(query).unwrap();
    let columns = statement.column_count();
    statement
        .query_map([], |row| (0..columns).map(|index| row.get(index)).collect())
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

pub(crate) fn count(connection: &Connection, table: &str) -> i64 {
    connection
        .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
            row.get(0)
        })
        .unwrap()
}

pub(crate) fn add_giro(vault: &Vault) -> String {
    vault
        .add_account(&NewAccount::new("Giro", AccountType::Giro))
        .unwrap()
}

pub(crate) fn add_depot(vault: &Vault) -> String {
    vault
        .add_account(&NewAccount::new("Depot", AccountType::Depot))
        .unwrap()
}

/// A transaction of July 2026.
pub(crate) fn transaction(day: i8, amount_cents: i64, dedup_hash: &str) -> NewTransaction {
    NewTransaction {
        booking_date: date(2026, 7, day),
        value_date: Some(date(2026, 7, day - 1)),
        amount_cents,
        currency: "EUR".to_owned(),
        counterparty: Some(format!("MERCHANT {dedup_hash}")),
        purpose: "test".to_owned(),
        booking_type: Some("Kartenzahlung".to_owned()),
        dedup_hash: dedup_hash.to_owned(),
    }
}

pub(crate) fn batch(kind: BatchKind, end_balance_cents: i64) -> NewImportBatch {
    NewImportBatch {
        kind,
        source_name: "statement.pdf".to_owned(),
        institution: None,
        statement_number: None,
        period_start: None,
        period_end: None,
        valuation_date: None,
        end_balance_cents: Some(end_balance_cents),
        reconciled: true,
        item_count: 2,
    }
}

pub(crate) fn holding(name: &str, quantity: &str, market_value_cents: i64) -> NewHolding {
    NewHolding {
        isin: None,
        wkn: None,
        name: name.to_owned(),
        quantity: quantity.to_owned(),
        price_text: None,
        market_value_cents,
        currency: "EUR".to_owned(),
        quote_at: None,
    }
}
