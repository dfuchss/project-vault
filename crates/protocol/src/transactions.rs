//! Lists of transactions. The UI gets all rows once and filters, sorts and selects them itself.

mod list_filter;
mod selection;

pub use list_filter::{
    CategoryFilter, ListFilter, SortOrder, has_reviewable, initial_review_filter, months_of,
    pending_count,
};
pub use selection::Selection;

use serde::{Deserialize, Serialize};

use crate::{CalendarDate, CategorySource, ImportBatchView};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransactionRow {
    pub id: String,
    pub account_id: String,
    pub booking_date: CalendarDate,
    pub value_date: Option<CalendarDate>,
    /// Negative is money out.
    pub amount_cents: i64,
    pub counterparty: Option<String>,
    pub purpose: String,
    pub booking_type: Option<String>,
    pub category_id: Option<String>,
    /// A proposal that waits for the user.
    pub suggested_category_id: Option<String>,
}

/// How many columns a CSV export has, and so how many titles it needs.
pub const EXPORT_COLUMNS: usize = 8;

/// What the inspector shows beyond the row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransactionDetails {
    pub transaction: TransactionRow,
    /// How the category was set.
    pub category_source: Option<CategorySource>,
    /// The suggestion if it may be accepted. Older vaults hold some that the sign of the amount
    /// rules out.
    pub acceptable_suggestion: Option<String>,
    /// The import it came from.
    pub origin: Option<ImportBatchView>,
}

/// What became of a category the user picked for one transaction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CorrectionOutcome {
    /// Only this transaction changed.
    Applied,
    /// Nothing changed yet: others look alike. Ask whether to apply it to this one only, or to
    /// all and to remember the `keyword` as a rule.
    NeedsConfirmation {
        keyword: String,
        other_matches: usize,
    },
}

/// A finished bulk assignment with what it takes to undo it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BulkAssignment {
    pub category_id: String,
    pub previous: Vec<PreviousCategory>,
}

/// The state of a transaction before a bulk assignment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreviousCategory {
    pub transaction_id: String,
    pub category_id: Option<String>,
    pub category_source: Option<CategorySource>,
    pub suggested_category_id: Option<String>,
}
