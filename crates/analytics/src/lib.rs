//! Spending analysis, recurring series and the cash-flow forecast (pure functions).

mod dashboard;
mod forecast;
mod merchant;
mod month;
mod numbers;
mod recurring;
mod totals;
mod transaction;

pub use dashboard::{
    DONUT_SLICES, DateRange, DisplayedIncome, DonutSlice, ManualSeries, Period, SALARY_CATEGORY_ID,
    SeriesCandidate, SeriesOverride, SeriesOverrides, display_label, displayed_income,
    donut_slices, hidden_series, listed_series, manual_series_candidates, months_with_data,
    spending_rows, years_with_data,
};
pub use forecast::{
    BalancePoint, BalanceProjection, VARIABLE_SPENDING_MONTHS, VariableSpending, forecast,
    forecast_start, monthly_fixed, project_balance, variable_monthly_spending,
};
pub use merchant::merchant_key;
pub use month::YearMonth;
pub use recurring::{AmountChange, Cadence, MIN_OCCURRENCES, RecurringSeries, detect};
pub use totals::{
    CategoryTotal, IncomeExpense, MonthlyFlow, income_expense, monthly_cashflow,
    spending_by_category,
};
pub use transaction::Transaction;
