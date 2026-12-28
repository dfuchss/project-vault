//! Recurring series: subscriptions, salary, rent, insurance. See `docs/FORECASTING.md`.

mod detect;
mod price_levels;

pub(crate) use detect::sort_for_listing;
pub use detect::{MIN_OCCURRENCES, detect};
pub(crate) use price_levels::is_same_amount;

use jiff::civil::Date;

use crate::month::plus_days;

/// How often a series recurs. Vaults store it by [`name`](Self::name), so the names are frozen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Cadence {
    Monthly,
    Quarterly,
    Yearly,
}

impl Cadence {
    /// Every value, in display order.
    pub const ALL: [Self; 3] = [Self::Monthly, Self::Quarterly, Self::Yearly];

    /// The stored name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Monthly => "MONTHLY",
            Self::Quarterly => "QUARTERLY",
            Self::Yearly => "YEARLY",
        }
    }

    /// The value with the stored `name`; an unknown name counts as monthly.
    pub fn from_stored(name: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|cadence| cadence.name() == name)
            .unwrap_or(Self::Monthly)
    }

    pub const fn months(self) -> i32 {
        match self {
            Self::Monthly => 1,
            Self::Quarterly => 3,
            Self::Yearly => 12,
        }
    }

    pub(crate) const fn approximate_days(self) -> i32 {
        match self {
            Self::Monthly => 30,
            Self::Quarterly => 91,
            Self::Yearly => 365,
        }
    }

    /// How long after its last occurrence a series still counts as alive: one period plus three
    /// weeks for a drifting billing day, weekends and the odd skipped month.
    pub(crate) const fn overdue_after_days(self) -> i32 {
        self.approximate_days() + 21
    }
}

/// A step of the amount, such as a rent increase.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AmountChange {
    pub previous_cents: i64,
    pub current_cents: i64,
    /// The first occurrence at the new level.
    pub since: Date,
}

/// A recurring transaction, detected or added by the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecurringSeries {
    pub merchant_key: String,
    pub label: String,
    pub category_id: Option<String>,
    pub cadence: Cadence,
    /// The current level (signed), not an average over the history.
    pub typical_amount_cents: i64,
    pub last_date: Date,
    pub next_expected_date: Date,
    pub occurrences: usize,
    /// Whether the series is still running. The forecast skips ended ones. Series added by the user
    /// never end.
    pub is_active: bool,
    pub amount_change: Option<AmountChange>,
    /// Every level so far, newest first. Empty for series added by the user.
    pub levels_cents: Vec<i64>,
}

impl RecurringSeries {
    /// When an ended series stops being worth listing: after twice the time it took to declare it
    /// ended, but at least half a year.
    pub fn forgettable_after(&self) -> Date {
        let days = (2 * self.cadence.overdue_after_days()).max(180);
        plus_days(self.last_date, days)
    }

    /// Whether `amount_cents` matches any level of the series, not only the current one.
    pub(crate) fn was_billed_at(&self, amount_cents: i64) -> bool {
        if self.levels_cents.is_empty() {
            return is_same_amount(amount_cents, self.typical_amount_cents);
        }
        self.levels_cents
            .iter()
            .any(|&level| is_same_amount(amount_cents, level))
    }
}
