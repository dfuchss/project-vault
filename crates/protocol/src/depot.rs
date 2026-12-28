use serde::{Deserialize, Serialize};

use crate::CalendarDate;

/// The snapshots of a Depot, and the newest one in full.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DepotView {
    /// Newest first.
    pub snapshots: Vec<SnapshotEntry>,
    pub newest: Option<DepotSnapshot>,
}

/// An entry of the snapshot picker.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotEntry {
    pub date: CalendarDate,
    /// Priced with live quotes instead of taken from a statement.
    pub is_live: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DepotSnapshot {
    pub date: CalendarDate,
    pub total_cents: i64,
    /// Highest value first.
    pub holdings: Vec<HoldingView>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HoldingView {
    pub name: String,
    pub isin: Option<String>,
    pub wkn: Option<String>,
    /// As stored: a decimal number, in older vaults in German notation.
    pub quantity: String,
    pub price: Option<String>,
    pub market_value_cents: i64,
    /// When the live price was quoted, in milliseconds since 1970; `None` for a statement value.
    pub quoted_at: Option<i64>,
}

/// What a refresh of the live prices did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum QuoteRefresh {
    /// Today's snapshot is stored.
    Refreshed {
        repriced: usize,
        /// Positions that keep their statement value, because they have no usable price.
        carried: usize,
        total_cents: i64,
    },
    /// Live prices are off for this account.
    Unavailable,
    /// There is no statement to take the positions from.
    NoStatement,
    /// A statement of today has the better values, and a refresh would overwrite it.
    StatementToday,
    /// No position got a price: offline, or the source does not answer.
    NoQuotes,
    /// The Depot changed while the prices were fetched, so they were dropped. Try again.
    Superseded,
}
