//! Projects the balance forward: the recurring series on their due dates plus the usual irregular
//! income and spending. See `docs/FORECASTING.md`.

mod irregular;

pub use irregular::{IrregularCashFlow, Spread};

use jiff::civil::Date;

use crate::{
    Cadence, IncomeExpense, RecurringSeries, Transaction, YearMonth,
    month::{days_between, plus_months},
    numbers::{round_to_cents, to_float},
    recurring::overdue_after_days,
};
use irregular::{CashMovements, covered_months};

/// How many months after the current one the forecast covers.
const FORECAST_MONTHS: i32 = 6;

/// What the balance does in a month, and where it is at the end of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ForecastMonth {
    pub month: YearMonth,
    /// The recurring series due in the month, as far as they are not in the balance yet.
    pub fixed: IncomeExpense,
    /// The irregular income minus the irregular spending.
    pub irregular_net_cents: i64,
    pub expected_cents: i64,
    /// The 80 % range. Equal to the expected balance as long as there is too little data for one.
    pub low_cents: i64,
    pub high_cents: i64,
}

/// The balance rolled forward from today's net worth.
#[derive(Debug, Clone, PartialEq)]
pub struct Forecast {
    pub start_cents: i64,
    /// `None` before the first full month of data.
    pub irregular: Option<IrregularCashFlow>,
    /// From the month the data reaches up to six months after the current one. Empty if there is
    /// nothing to project.
    pub months: Vec<ForecastMonth>,
}

impl Forecast {
    /// The change up to the last month.
    pub fn change_cents(&self) -> i64 {
        self.months
            .last()
            .map_or(0, |end| end.expected_cents - self.start_cents)
    }

    /// Whether the balance may fall below zero.
    pub fn may_fall_short(&self) -> bool {
        self.start_cents < 0 || self.months.iter().any(|month| month.low_cents < 0)
    }
}

/// Projects `net_worth_cents` with the running ones of the `listed` series and the irregular rest
/// of the history.
///
/// The net worth is as old as the data, so the projection starts on the day of the newest
/// transaction. The first month is what is left of that month.
pub fn forecast(
    transactions: &[Transaction],
    detected: &[RecurringSeries],
    listed: &[RecurringSeries],
    net_worth_cents: i64,
    today: Date,
) -> Forecast {
    let newest = transactions
        .iter()
        .map(|transaction| transaction.date)
        .max();
    let data_end = newest.map_or(today, |newest| newest.min(today));
    let projected: Vec<&RecurringSeries> =
        listed.iter().filter(|series| series.is_active).collect();
    // The payments of an ended series do not come back, so they say nothing about the future.
    let ended = detected.iter().filter(|series| !series.is_active);

    let movements = CashMovements::new(transactions);
    let irregular = covered_months(transactions, data_end).map(|covered| {
        let explained: Vec<&RecurringSeries> = projected.iter().copied().chain(ended).collect();
        IrregularCashFlow::estimate(&movements.irregular(&explained), covered)
    });

    let last_month = YearMonth::from(today).plus_months(FORECAST_MONTHS);
    let mut fixed = empty_months(data_end.into(), last_month);
    for series in projected {
        let due = first_due(series, movements.last_payment(series), data_end);
        add_occurrences(&mut fixed, series, due);
    }
    let has_fixed_items = fixed
        .iter()
        .any(|(_, totals)| *totals != IncomeExpense::default());
    let months = if has_fixed_items || irregular.is_some() {
        roll_forward(net_worth_cents, &fixed, irregular.as_ref(), data_end)
    } else {
        Vec::new()
    };
    Forecast {
        start_cents: net_worth_cents,
        irregular,
        months,
    }
}

fn empty_months(first: YearMonth, last: YearMonth) -> Vec<(YearMonth, IncomeExpense)> {
    (0..=first.months_until(last))
        .map(|offset| (first.plus_months(offset), IncomeExpense::default()))
        .collect()
}

/// The first occurrence that is not in the data yet. It may be a little overdue: a salary that is
/// a day late still comes. A series of the user has no dates of its own payments, so
/// `last_payment` tells what it already did.
fn first_due(series: &RecurringSeries, last_payment: Option<Date>, data_end: Date) -> Date {
    let is_manual = series.manual_id().is_some();
    if is_manual && series.next_expected_date > data_end {
        return series.next_expected_date;
    }
    let period = series.cadence.months();
    let mut last = series.last_date;
    if is_manual {
        last = last_payment.map_or(last, |payment| payment.max(last));
    }
    // Only a series of the user can be overdue for longer; what it missed is not made up for.
    while days_between(last, data_end) > i64::from(overdue_after_days(series.cadence)) {
        last = plus_months(last, period);
    }
    plus_months(last, period)
}

/// Adds the series to its months from `due` on; an overdue payment comes in the first month.
fn add_occurrences(months: &mut [(YearMonth, IncomeExpense)], series: &RecurringSeries, due: Date) {
    let Some(&(first_month, _)) = months.first() else {
        return;
    };
    let mut offset = first_month.months_until(due.into());
    while let Some((_, totals)) = months.get_mut(usize::try_from(offset.max(0)).unwrap_or(0)) {
        totals.add(series.typical_amount_cents);
        offset += series.cadence.months();
    }
}

fn roll_forward(
    net_worth_cents: i64,
    fixed: &[(YearMonth, IncomeExpense)],
    irregular: Option<&IrregularCashFlow>,
    data_end: Date,
) -> Vec<ForecastMonth> {
    let days_in_month = f64::from(data_end.days_in_month());
    let rest_of_first_month = (days_in_month - f64::from(data_end.day())) / days_in_month;
    let net_cents = irregular.map_or(0, |irregular| irregular.totals.net_cents());
    let spread = irregular.and_then(|irregular| irregular.spread);

    let mut expected_cents = net_worth_cents;
    let mut elapsed_months = 0.0;
    fixed
        .iter()
        .enumerate()
        .map(|(index, &(month, fixed))| {
            let share = if index == 0 { rest_of_first_month } else { 1.0 };
            elapsed_months += share;
            let irregular_net_cents = round_to_cents(to_float(net_cents) * share);
            expected_cents += fixed.net_cents() + irregular_net_cents;
            let half_width = spread.map_or(0, |spread| spread.half_width_cents(elapsed_months));
            ForecastMonth {
                month,
                fixed,
                irregular_net_cents,
                expected_cents,
                low_cents: expected_cents - half_width,
                high_cents: expected_cents + half_width,
            }
        })
        .collect()
}

/// The fixed income and costs of an average month: the running series, a quarterly one with a third
/// of its amount and a yearly one with a twelfth.
pub fn monthly_fixed(series: &[RecurringSeries]) -> IncomeExpense {
    let mut yearly = IncomeExpense::default();
    for series in series.iter().filter(|series| series.is_active) {
        let times_a_year = match series.cadence {
            Cadence::Monthly => 12,
            Cadence::Quarterly => 4,
            Cadence::Yearly => 1,
        };
        yearly.add(series.typical_amount_cents * times_a_year);
    }
    let monthly = |cents| round_to_cents(to_float(cents) / 12.0);
    IncomeExpense {
        income_cents: monthly(yearly.income_cents),
        expense_cents: monthly(yearly.expense_cents),
    }
}
