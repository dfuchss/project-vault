use std::collections::HashSet;

use jiff::civil::Date;
use rusqlite::Row;

use crate::{
    CategorySource, StoreError, Vault,
    column::{epoch_day, read_date, read_known_name, read_optional_date},
    vault::{new_id, now},
};

/// A stored booking of an account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transaction {
    pub id: String,
    pub account_id: String,
    pub booking_date: Date,
    pub value_date: Option<Date>,
    pub amount_cents: i64,
    pub currency: String,
    pub counterparty: Option<String>,
    pub purpose: String,
    pub booking_type: Option<String>,
    pub category_id: Option<String>,
    pub category_source: Option<CategorySource>,
    /// A proposal that waits for the user's confirmation.
    pub suggested_category_id: Option<String>,
    pub import_batch_id: Option<String>,
    pub dedup_hash: String,
    pub created_at: i64,
}

impl Transaction {
    fn read(row: &Row<'_>) -> Result<Self, StoreError> {
        Ok(Self {
            id: row.get("id")?,
            account_id: row.get("accountId")?,
            booking_date: read_date(row, "bookingDate")?,
            value_date: read_optional_date(row, "valueDate")?,
            amount_cents: row.get("amountCents")?,
            currency: row.get("currency")?,
            counterparty: row.get("counterparty")?,
            purpose: row.get("purpose")?,
            booking_type: row.get("bookingType")?,
            category_id: row.get("categoryId")?,
            category_source: read_known_name(row, "categorySource", CategorySource::from_name)?,
            suggested_category_id: row.get("suggestedCategoryId")?,
            import_batch_id: row.get("importBatchId")?,
            dedup_hash: row.get("dedupHash")?,
            created_at: row.get("createdAt")?,
        })
    }
}

/// A transaction to store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewTransaction {
    pub booking_date: Date,
    pub value_date: Option<Date>,
    pub amount_cents: i64,
    pub currency: String,
    pub counterparty: Option<String>,
    pub purpose: String,
    pub booking_type: Option<String>,
    /// Unique per account, so that a repeated import adds nothing.
    pub dedup_hash: String,
}

impl Vault {
    /// The transactions of an account, newest booking first.
    pub fn transactions(&self, account_id: &str) -> Result<Vec<Transaction>, StoreError> {
        self.query(
            "SELECT * FROM txn WHERE accountId = ? ORDER BY bookingDate DESC, id",
            [account_id],
            Transaction::read,
        )
    }

    pub fn transaction(&self, id: &str) -> Result<Option<Transaction>, StoreError> {
        self.query_optional("SELECT * FROM txn WHERE id = ?1", [id], Transaction::read)
    }

    pub fn transaction_count(&self, account_id: &str) -> Result<i64, StoreError> {
        self.query_number("SELECT COUNT(*) FROM txn WHERE accountId = ?", account_id)
    }

    /// How many transactions of an account have no category.
    pub fn uncategorized_count(&self, account_id: &str) -> Result<i64, StoreError> {
        self.query_number(
            "SELECT COUNT(*) FROM txn WHERE accountId = ? AND categoryId IS NULL",
            account_id,
        )
    }

    pub fn existing_dedup_hashes(&self, account_id: &str) -> Result<HashSet<String>, StoreError> {
        let hashes = self.query(
            "SELECT dedupHash FROM txn WHERE accountId = ?",
            [account_id],
            |row| Ok(row.get(0)?),
        )?;
        Ok(hashes.into_iter().collect())
    }

    /// Stores the transactions whose hash is new to the account and returns how many those were.
    pub fn insert_transactions(
        &self,
        account_id: &str,
        batch_id: Option<&str>,
        transactions: &[NewTransaction],
    ) -> Result<usize, StoreError> {
        self.in_transaction(|| {
            let mut inserted = 0;
            for transaction in transactions {
                inserted += self.insert_transaction(account_id, batch_id, transaction)?;
            }
            Ok(inserted)
        })
    }

    fn insert_transaction(
        &self,
        account_id: &str,
        batch_id: Option<&str>,
        transaction: &NewTransaction,
    ) -> Result<usize, StoreError> {
        self.execute(
            "INSERT OR IGNORE INTO txn(id, accountId, bookingDate, valueDate, amountCents, currency, counterparty, purpose, bookingType, importBatchId, dedupHash, createdAt)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            (
                new_id(),
                account_id,
                epoch_day(transaction.booking_date),
                transaction.value_date.map(epoch_day),
                transaction.amount_cents,
                &transaction.currency,
                &transaction.counterparty,
                &transaction.purpose,
                &transaction.booking_type,
                batch_id,
                &transaction.dedup_hash,
                now(),
            ),
        )
    }

    /// Sets or clears the category of a transaction.
    pub fn set_transaction_category(
        &self,
        transaction_id: &str,
        category_id: Option<&str>,
        source: Option<CategorySource>,
    ) -> Result<(), StoreError> {
        self.execute(
            "UPDATE txn SET categoryId = ?, categorySource = ? WHERE id = ?",
            (
                category_id,
                source.map(CategorySource::name),
                transaction_id,
            ),
        )?;
        Ok(())
    }

    pub fn set_suggested_category(
        &self,
        transaction_id: &str,
        category_id: &str,
    ) -> Result<(), StoreError> {
        self.execute(
            "UPDATE txn SET suggestedCategoryId = ? WHERE id = ?",
            [category_id, transaction_id],
        )?;
        Ok(())
    }

    pub fn clear_suggestion(&self, transaction_id: &str) -> Result<(), StoreError> {
        self.execute(
            "UPDATE txn SET suggestedCategoryId = NULL WHERE id = ?",
            [transaction_id],
        )?;
        Ok(())
    }
}
