use std::collections::HashMap;

use jiff::civil::Date;
use vault_analytics::{
    MIN_OCCURRENCES, ManualSeries, RecurringSeries, SeriesOverride, SeriesOverrides, Transaction,
    detect, display_label, hidden_series, listed_series,
};
use vault_protocol::{AmountChange, CategoryKind, SeriesOrigin, SeriesView, TransactionRow};
use vault_store::Vault;

use crate::{
    convert::{calendar_date, transaction_row},
    error::StepResult,
    lookup::accounts_of,
};

/// Everything the dashboard is computed from.
pub(super) struct History {
    /// Account by account.
    pub(super) transactions: Vec<Transaction>,
    /// The same transactions for the UI, in the same order.
    rows: Vec<TransactionRow>,
    pub(super) net_worth_cents: i64,
    overrides: SeriesOverrides,
    manual: Vec<ManualSeries>,
}

/// The recurring series of a [`History`].
pub(super) struct Series {
    pub(super) detected: Vec<RecurringSeries>,
    pub(super) listed: Vec<RecurringSeries>,
    pub(super) hidden: Vec<RecurringSeries>,
}

impl History {
    pub(super) fn read(vault: &Vault, profile_id: Option<&str>) -> StepResult<Self> {
        let kinds: HashMap<String, CategoryKind> = vault
            .categories()?
            .into_iter()
            .map(|category| (category.id, category.kind))
            .collect();
        let (mut transactions, mut rows, mut net_worth_cents) = (Vec::new(), Vec::new(), 0);
        for account in accounts_of(vault, profile_id)? {
            net_worth_cents += vault
                .current_balance_cents(&account.id)?
                .unwrap_or_default();
            for transaction in vault.transactions(&account.id)? {
                let category_id = transaction.category_id.clone();
                transactions.push(Transaction {
                    account_id: account.id.clone(),
                    amount_cents: transaction.amount_cents,
                    date: transaction.booking_date,
                    kind: category_id.as_ref().and_then(|id| kinds.get(id).copied()),
                    category_id,
                    counterparty: transaction.counterparty.clone(),
                });
                rows.push(transaction_row(transaction));
            }
        }
        Ok(Self {
            transactions,
            rows,
            net_worth_cents,
            overrides: read_overrides(vault)?,
            manual: read_manual_series(vault)?,
        })
    }

    pub(super) fn detected(&self, today: Date) -> Vec<RecurringSeries> {
        detect(&self.transactions, MIN_OCCURRENCES, Some(today))
    }

    pub(super) fn series(&self, today: Date) -> Series {
        let detected = self.detected(today);
        Series {
            listed: listed_series(&detected, &self.overrides, &self.manual, today),
            hidden: hidden_series(&detected, &self.overrides, today),
            detected,
        }
    }

    pub(super) fn series_views(&self, series: &[RecurringSeries]) -> Vec<SeriesView> {
        series
            .iter()
            .map(|series| self.series_view(series))
            .collect()
    }

    fn series_view(&self, series: &RecurringSeries) -> SeriesView {
        let origin = match series.manual_id() {
            Some(id) => SeriesOrigin::Manual { id: id.to_owned() },
            None => SeriesOrigin::Detected {
                merchant_key: series.merchant_key.clone(),
                detected_label: series.label.clone(),
            },
        };
        SeriesView {
            origin,
            label: display_label(series, &self.overrides).to_owned(),
            category_id: series.category_id.clone(),
            cadence: series.cadence,
            amount_cents: series.typical_amount_cents,
            next_date: calendar_date(series.next_expected_date),
            last_date: calendar_date(series.last_date),
            is_active: series.is_active,
            amount_change: series.amount_change.map(|change| AmountChange {
                previous_cents: change.previous_cents,
                current_cents: change.current_cents,
                since: calendar_date(change.since),
            }),
        }
    }

    /// The row for the UI of one of the `transactions`.
    pub(super) fn row_of(&self, transaction: &Transaction) -> Option<TransactionRow> {
        let index = self.transactions.element_offset(transaction)?;
        self.rows.get(index).cloned()
    }
}

fn read_overrides(vault: &Vault) -> StepResult<SeriesOverrides> {
    let stored = vault.recurring_overrides()?;
    Ok(stored
        .into_iter()
        .map(|(key, change)| {
            let change = SeriesOverride {
                label: change.label,
                is_hidden: change.hidden,
            };
            (key, change)
        })
        .collect())
}

fn read_manual_series(vault: &Vault) -> StepResult<Vec<ManualSeries>> {
    let stored = vault.manual_recurring()?;
    Ok(stored
        .into_iter()
        .map(|series| ManualSeries {
            id: series.id,
            label: series.label,
            category_id: series.category_id,
            cadence: series.cadence,
            amount_cents: series.amount_cents,
            next_date: series.next_date,
        })
        .collect())
}
