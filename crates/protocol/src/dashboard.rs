use serde::{Deserialize, Serialize};

use crate::{Cadence, CalendarDate, CalendarMonth};

/// A period the user can select.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Period {
    AllTime,
    /// The last N months are whole calendar months including the current one.
    Last3Months,
    Last6Months,
    Last12Months,
    /// Up to today.
    YearToDate,
    Year(i16),
    Month(CalendarMonth),
    /// Both days are included; a missing one leaves that side open.
    Custom {
        from: Option<CalendarDate>,
        to: Option<CalendarDate>,
    },
}

/// The dashboard. The totals and the spending belong to the `period`; the cash flow and the
/// forecast always use the full history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DashboardView {
    pub period: Period,
    /// The years with transactions, newest first.
    pub years: Vec<i16>,
    /// The months with transactions, newest first.
    pub months: Vec<CalendarMonth>,
    pub totals: PeriodTotals,
    /// The spending donut, biggest slice first. The slices add up to the expenses.
    pub spending: Vec<SpendingSlice>,
    pub cash_flow: CashFlow,
    pub recurring: Vec<SeriesView>,
    /// The detected series the user has hidden.
    pub hidden_series: Vec<SeriesView>,
    pub forecast: ForecastView,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeriodTotals {
    /// Today, whatever the period.
    pub net_worth_cents: i64,
    pub income_cents: i64,
    pub expense_cents: i64,
    pub net_cents: i64,
    /// The month has no income yet, so the income is the last salary and the net uses it.
    pub is_income_expected: bool,
}

/// A slice of the spending donut.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpendingSlice {
    /// `None` stands for the uncategorized spending.
    pub category_ids: Vec<Option<String>>,
    pub amount_cents: i64,
}

impl SpendingSlice {
    /// Whether it merges the categories that are too small for their own slice.
    pub fn is_other(&self) -> bool {
        self.category_ids.len() > 1
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CashFlow {
    /// The latest twelve months with transactions, oldest first.
    pub months: Vec<MonthTotals>,
    /// The highest income or expense of any month ever, the length of a full bar.
    pub peak_cents: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonthTotals {
    pub month: CalendarMonth,
    pub income_cents: i64,
    pub expense_cents: i64,
}

impl MonthTotals {
    pub const fn net_cents(&self) -> i64 {
        self.income_cents - self.expense_cents
    }
}

/// A recurring payment or income.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeriesView {
    pub origin: SeriesOrigin,
    /// The user's own name for it, else the detected one.
    pub label: String,
    pub category_id: Option<String>,
    pub cadence: Cadence,
    pub amount_cents: i64,
    pub next_date: CalendarDate,
    pub last_date: CalendarDate,
    /// An ended series is listed for a while but not projected.
    pub is_active: bool,
    pub amount_change: Option<AmountChange>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SeriesOrigin {
    /// Found in the transactions; the key identifies it when it is renamed or hidden.
    Detected {
        merchant_key: String,
        detected_label: String,
    },
    /// Added by the user.
    Manual { id: String },
}

/// A new price level of a series.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AmountChange {
    pub previous_cents: i64,
    pub current_cents: i64,
    pub since: CalendarDate,
}

/// A counterparty to base an own series on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeriesCandidate {
    pub label: String,
    /// The median of its transactions.
    pub amount_cents: i64,
    pub last_date: CalendarDate,
    pub category_id: Option<String>,
    pub transactions: usize,
}

/// A series of the user to add or to rewrite.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManualSeriesInput {
    pub label: String,
    pub category_id: Option<String>,
    pub cadence: Cadence,
    /// Negative for an expense.
    pub amount_cents: i64,
    pub next_date: CalendarDate,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForecastView {
    /// The monthly income and costs from the active recurring series.
    pub fixed_income_cents: i64,
    pub fixed_expense_cents: i64,
    /// The other spending; `None` without any so far.
    pub variable: Option<VariableSpending>,
    /// `None` if there is nothing to project.
    pub projection: Option<BalanceProjection>,
}

/// An estimate from the latest months.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct VariableSpending {
    pub mean_cents: i64,
    pub std_dev_cents: i64,
    pub sample_months: u32,
}

/// The net worth rolled forward. Starts from [`PeriodTotals::net_worth_cents`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BalanceProjection {
    /// The next months, oldest first.
    pub points: Vec<BalancePoint>,
    /// Between today and the last month.
    pub change_cents: i64,
    /// Whether the balance may drop below zero.
    pub may_fall_short: bool,
}

/// The expected balance at the end of a month, with one standard deviation around it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BalancePoint {
    pub month: CalendarMonth,
    pub expected_cents: i64,
    pub low_cents: i64,
    pub high_cents: i64,
}
