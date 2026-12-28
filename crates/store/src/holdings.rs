//! Depot holdings, kept as one snapshot per valuation date.

use std::collections::BTreeSet;

use jiff::civil::Date;
use rusqlite::Row;

use crate::{
    StoreError, Vault,
    column::{epoch_day, read_date, read_optional_date},
    vault::new_id,
};

/// A stored position of a Depot snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Holding {
    pub id: String,
    pub account_id: String,
    pub import_batch_id: Option<String>,
    pub isin: Option<String>,
    pub wkn: Option<String>,
    pub name: String,
    /// The stored text, trailing zeros included. Older vaults may hold German number formats.
    pub quantity: String,
    pub price_text: Option<String>,
    pub market_value_cents: i64,
    pub currency: String,
    pub valuation_date: Option<Date>,
    /// When the live price was quoted; `None` for the value of a statement.
    pub quote_at: Option<i64>,
}

impl Holding {
    fn read(row: &Row<'_>) -> Result<Self, StoreError> {
        Ok(Self {
            id: row.get("id")?,
            account_id: row.get("accountId")?,
            import_batch_id: row.get("importBatchId")?,
            isin: row.get("isin")?,
            wkn: row.get("wkn")?,
            name: row.get("name")?,
            quantity: row.get("quantity")?,
            price_text: row.get("priceText")?,
            market_value_cents: row.get("marketValueCents")?,
            currency: row.get("currency")?,
            valuation_date: read_optional_date(row, "valuationDate")?,
            quote_at: row.get("quoteAt")?,
        })
    }
}

/// A position to store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewHolding {
    pub isin: Option<String>,
    pub wkn: Option<String>,
    pub name: String,
    /// A plain decimal number with a dot (`2.50000`), stored as it is.
    pub quantity: String,
    pub price_text: Option<String>,
    pub market_value_cents: i64,
    pub currency: String,
    /// When the live price was quoted; `None` for the value of a statement.
    pub quote_at: Option<i64>,
}

impl Vault {
    /// The dates of all snapshots of an account, newest first.
    pub fn valuation_dates(&self, account_id: &str) -> Result<Vec<Date>, StoreError> {
        self.query(
            "SELECT DISTINCT valuationDate FROM holding
             WHERE accountId = ? AND valuationDate IS NOT NULL
             ORDER BY valuationDate DESC",
            [account_id],
            |row| read_date(row, "valuationDate"),
        )
    }

    /// The dates of the snapshots that came from a statement, newest first. Holdings without a
    /// batch predate import batches, so they count as well.
    pub fn statement_valuation_dates(&self, account_id: &str) -> Result<Vec<Date>, StoreError> {
        self.query(
            "SELECT DISTINCT holding.valuationDate AS valuationDate FROM holding
             LEFT JOIN importBatch ON importBatch.id = holding.importBatchId
             WHERE holding.accountId = ? AND holding.valuationDate IS NOT NULL
               AND (importBatch.kind IS NULL OR importBatch.kind != 'LIVE')
             ORDER BY holding.valuationDate DESC",
            [account_id],
            |row| read_date(row, "valuationDate"),
        )
    }

    /// The dates of the snapshots that came from a refresh of live prices.
    pub fn live_valuation_dates(&self, account_id: &str) -> Result<BTreeSet<Date>, StoreError> {
        let dates = self.query(
            "SELECT DISTINCT holding.valuationDate AS valuationDate FROM holding
             JOIN importBatch ON importBatch.id = holding.importBatchId
             WHERE holding.accountId = ? AND holding.valuationDate IS NOT NULL
               AND importBatch.kind = 'LIVE'",
            [account_id],
            |row| read_date(row, "valuationDate"),
        )?;
        Ok(dates.into_iter().collect())
    }

    /// The holdings of the newest snapshot, highest value first.
    pub fn latest_holdings(&self, account_id: &str) -> Result<Vec<Holding>, StoreError> {
        self.query(
            "SELECT * FROM holding WHERE accountId = ?1
               AND valuationDate = (SELECT MAX(valuationDate) FROM holding WHERE accountId = ?1)
             ORDER BY marketValueCents DESC, rowid",
            [account_id],
            Holding::read,
        )
    }

    /// The holdings of one snapshot, highest value first.
    pub fn holdings_for_valuation_date(
        &self,
        account_id: &str,
        valuation_date: Date,
    ) -> Result<Vec<Holding>, StoreError> {
        self.query(
            "SELECT * FROM holding WHERE accountId = ? AND valuationDate = ?
             ORDER BY marketValueCents DESC, rowid",
            (account_id, epoch_day(valuation_date)),
            Holding::read,
        )
    }

    /// Stores a snapshot and replaces the one of the same date, if any.
    pub fn store_depot_snapshot(
        &self,
        account_id: &str,
        valuation_date: Option<Date>,
        batch_id: Option<&str>,
        holdings: &[NewHolding],
    ) -> Result<(), StoreError> {
        let day = valuation_date.map(epoch_day);
        self.in_transaction(|| {
            // Without a date nothing is replaced: NULL equals no date.
            self.execute(
                "DELETE FROM holding WHERE accountId = ? AND valuationDate = ?",
                (account_id, day),
            )?;
            for holding in holdings {
                self.execute(
                    "INSERT INTO holding(id, accountId, importBatchId, isin, wkn, name, quantity, priceText, marketValueCents, currency, valuationDate, quoteAt)
                     VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                    (
                        new_id(),
                        account_id,
                        batch_id,
                        &holding.isin,
                        &holding.wkn,
                        &holding.name,
                        &holding.quantity,
                        &holding.price_text,
                        holding.market_value_cents,
                        &holding.currency,
                        day,
                        holding.quote_at,
                    ),
                )?;
            }
            Ok(())
        })
    }
}
