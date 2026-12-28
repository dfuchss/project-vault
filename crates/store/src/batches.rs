use jiff::civil::Date;
use rusqlite::Row;

use crate::{
    BatchKind, StoreError, Vault,
    column::{epoch_day, read_known_name, read_optional_date},
    vault::{new_id, now},
};

/// Where stored entries came from: one imported file or one refresh of live prices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportBatch {
    pub id: String,
    pub account_id: String,
    /// `None` for a kind of a newer app version.
    pub kind: Option<BatchKind>,
    /// The name of the imported file, or of the quote source.
    pub source_name: String,
    pub institution: Option<String>,
    pub statement_number: Option<String>,
    pub period_start: Option<Date>,
    pub period_end: Option<Date>,
    pub valuation_date: Option<Date>,
    /// The closing balance, or the total value of a Depot.
    pub end_balance_cents: Option<i64>,
    /// Whether the integrity check of the statement passed.
    pub reconciled: bool,
    pub imported_at: i64,
    pub item_count: u32,
}

impl ImportBatch {
    fn read(row: &Row<'_>) -> Result<Self, StoreError> {
        Ok(Self {
            id: row.get("id")?,
            account_id: row.get("accountId")?,
            kind: read_known_name(row, "kind", BatchKind::from_name)?,
            source_name: row.get("sourceName")?,
            institution: row.get("institution")?,
            statement_number: row.get("statementNumber")?,
            period_start: read_optional_date(row, "periodStart")?,
            period_end: read_optional_date(row, "periodEnd")?,
            valuation_date: read_optional_date(row, "valuationDate")?,
            end_balance_cents: row.get("endBalanceCents")?,
            reconciled: row.get("reconciled")?,
            imported_at: row.get("importedAt")?,
            item_count: row.get("itemCount")?,
        })
    }
}

/// An import batch to record; see [`ImportBatch`] for the fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewImportBatch {
    pub kind: BatchKind,
    pub source_name: String,
    pub institution: Option<String>,
    pub statement_number: Option<String>,
    pub period_start: Option<Date>,
    pub period_end: Option<Date>,
    pub valuation_date: Option<Date>,
    pub end_balance_cents: Option<i64>,
    pub reconciled: bool,
    pub item_count: u32,
}

impl Vault {
    /// Records an import and returns the id of its batch.
    pub fn create_batch(
        &self,
        account_id: &str,
        batch: &NewImportBatch,
    ) -> Result<String, StoreError> {
        let id = new_id();
        self.execute(
            "INSERT INTO importBatch(id, accountId, kind, sourceName, institution, statementNumber, periodStart, periodEnd, valuationDate, endBalanceCents, reconciled, importedAt, itemCount)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            (
                &id,
                account_id,
                batch.kind.name(),
                &batch.source_name,
                &batch.institution,
                &batch.statement_number,
                batch.period_start.map(epoch_day),
                batch.period_end.map(epoch_day),
                batch.valuation_date.map(epoch_day),
                batch.end_balance_cents,
                batch.reconciled,
                now(),
                batch.item_count,
            ),
        )?;
        Ok(id)
    }

    /// The imports of an account, newest first.
    pub fn batches(&self, account_id: &str) -> Result<Vec<ImportBatch>, StoreError> {
        // Two imports may share a millisecond; the later row is the newer one.
        self.query(
            "SELECT * FROM importBatch WHERE accountId = ? ORDER BY importedAt DESC, rowid DESC",
            [account_id],
            ImportBatch::read,
        )
    }

    pub fn batch(&self, id: &str) -> Result<Option<ImportBatch>, StoreError> {
        self.query_optional(
            "SELECT * FROM importBatch WHERE id = ?",
            [id],
            ImportBatch::read,
        )
    }

    /// Reverts an import: deletes the batch with its transactions and holdings.
    pub fn delete_batch(&self, id: &str) -> Result<(), StoreError> {
        self.in_transaction(|| {
            self.execute("DELETE FROM txn WHERE importBatchId = ?", [id])?;
            self.execute("DELETE FROM holding WHERE importBatchId = ?", [id])?;
            self.execute("DELETE FROM importBatch WHERE id = ?", [id])?;
            Ok(())
        })
    }
}
