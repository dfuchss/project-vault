//! What the user adds to the detected recurring series: overrides and series of their own.

use std::collections::BTreeMap;

use jiff::civil::Date;

use crate::{
    Cadence, StoreError, Vault,
    column::{epoch_day, read_date, read_known_name},
    vault::{new_id, now},
};

/// A user's change to a detected series.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecurringOverride {
    /// The key by which the analytics group a merchant's payments.
    pub merchant_key: String,
    pub label: Option<String>,
    pub hidden: bool,
}

/// A series the user added by hand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManualRecurring {
    pub id: String,
    pub label: String,
    pub category_id: Option<String>,
    pub cadence: Cadence,
    /// Negative for an expense.
    pub amount_cents: i64,
    pub next_date: Date,
}

/// The content of a manual series to add or to rewrite.
#[derive(Debug, Clone, Copy)]
pub struct NewManualRecurring<'a> {
    pub label: &'a str,
    pub category_id: Option<&'a str>,
    pub cadence: Cadence,
    pub amount_cents: i64,
    pub next_date: Date,
}

impl Vault {
    /// Every override by its merchant key.
    pub fn recurring_overrides(&self) -> Result<BTreeMap<String, RecurringOverride>, StoreError> {
        let overrides = self.query("SELECT * FROM recurringOverride", [], |row| {
            Ok(RecurringOverride {
                merchant_key: row.get("merchantKey")?,
                label: row.get("label")?,
                hidden: row.get("hidden")?,
            })
        })?;
        Ok(overrides
            .into_iter()
            .map(|entry| (entry.merchant_key.clone(), entry))
            .collect())
    }

    /// Renames or hides a detected series, replacing an earlier override.
    pub fn set_recurring_override(
        &self,
        merchant_key: &str,
        label: Option<&str>,
        hidden: bool,
    ) -> Result<(), StoreError> {
        self.execute(
            "INSERT OR REPLACE INTO recurringOverride(merchantKey, label, hidden, createdAt)
             VALUES (?, ?, ?, ?)",
            (merchant_key, label, hidden, now()),
        )?;
        Ok(())
    }

    pub fn clear_recurring_override(&self, merchant_key: &str) -> Result<(), StoreError> {
        self.execute(
            "DELETE FROM recurringOverride WHERE merchantKey = ?",
            [merchant_key],
        )?;
        Ok(())
    }

    /// Every manual series, oldest first.
    pub fn manual_recurring(&self) -> Result<Vec<ManualRecurring>, StoreError> {
        self.query(
            "SELECT * FROM recurringManual ORDER BY createdAt, rowid",
            [],
            |row| {
                Ok(ManualRecurring {
                    id: row.get("id")?,
                    label: row.get("label")?,
                    category_id: row.get("categoryId")?,
                    cadence: read_known_name(row, "cadence", Cadence::from_name)?
                        .unwrap_or(Cadence::Monthly),
                    amount_cents: row.get("amountCents")?,
                    next_date: read_date(row, "nextDate")?,
                })
            },
        )
    }

    /// Adds a manual series and returns its id.
    pub fn add_manual_recurring(
        &self,
        series: &NewManualRecurring<'_>,
    ) -> Result<String, StoreError> {
        let id = new_id();
        self.execute(
            "INSERT INTO recurringManual(id, label, categoryId, cadence, amountCents, nextDate, createdAt)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
            (
                &id,
                series.label,
                series.category_id,
                series.cadence.name(),
                series.amount_cents,
                epoch_day(series.next_date),
                now(),
            ),
        )?;
        Ok(id)
    }

    pub fn update_manual_recurring(
        &self,
        id: &str,
        series: &NewManualRecurring<'_>,
    ) -> Result<(), StoreError> {
        self.execute(
            "UPDATE recurringManual SET label = ?, categoryId = ?, cadence = ?, amountCents = ?, nextDate = ?
             WHERE id = ?",
            (
                series.label,
                series.category_id,
                series.cadence.name(),
                series.amount_cents,
                epoch_day(series.next_date),
                id,
            ),
        )?;
        Ok(())
    }

    pub fn delete_manual_recurring(&self, id: &str) -> Result<(), StoreError> {
        self.execute("DELETE FROM recurringManual WHERE id = ?", [id])?;
        Ok(())
    }
}
