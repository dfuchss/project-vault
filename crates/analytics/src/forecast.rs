//! Projects recurring series and the balance forward. See `docs/FORECASTING.md`.

use std::collections::BTreeMap;

use jiff::civil::Date;

use crate::{
    Cadence, IncomeExpense, MonthlyFlow, RecurringSeries, Transaction, YearMonth, merchant_key,
    numbers::{round_to_cents, to_float},
};

/// The usual window of [`variable_monthly_spending`].
pub const VARIABLE_SPENDING_MONTHS: usize = 12;

/// The monthly spending that is not a fixed bill: groceries, fuel, one-off shopping.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct VariableSpending {
    pub mean_cents: i64,
    /// The population standard deviation.
    pub std_dev_cents: i64,
    pub sample_months: u32,
}

/// The balance expected at the end of a month.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BalancePoint {
    pub month: YearMonth,
    pub expected_cents: i64,
    pub low_cents: i64,
    pub high_cents: i64,
}

/// The balance rolled forward from today's net worth.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BalanceProjection {
    pub start_cents: i64,
    pub points: Vec<BalancePoint>,
}

impl BalanceProjection {
    /// The change up to the last month.
    pub fn change_cents(&self) -> i64 {
        self.points
            .last()
            .map_or(0, |end| end.expected_cents - self.start_cents)
    }

    /// Whether the balance may fall below zero.
    pub fn may_fall_short(&self) -> bool {
        self.start_cents < 0 || self.points.iter().any(|point| point.low_cents < 0)
    }
}

/// The first month to project: the next one, because the current month is partly over.
pub fn forecast_start(today: Date) -> YearMonth {
    YearMonth::from(today).plus_months(1)
}

/// Projects the running series over `months` months beginning with `start`.
pub fn forecast(series: &[RecurringSeries], start: YearMonth, months: u16) -> Vec<MonthlyFlow> {
    let mut flows: Vec<MonthlyFlow> = (0..i32::from(months))
        .map(|offset| MonthlyFlow {
            month: start.plus_months(offset),
            totals: IncomeExpense::default(),
        })
        .collect();
    for series in series.iter().filter(|series| series.is_active) {
        let period = series.cadence.months();
        let due = start.months_until(series.next_expected_date.into());
        // A date before the start moves forward by whole periods.
        let first = if due < 0 { due.rem_euclid(period) } else { due };
        for offset in (first..i32::from(months)).step_by(period.unsigned_abs() as usize) {
            flows[offset.unsigned_abs() as usize]
                .totals
                .add(series.typical_amount_cents);
        }
    }
    flows
}

/// The fixed income and costs of a typical month: the running monthly series.
pub fn monthly_fixed(series: &[RecurringSeries]) -> IncomeExpense {
    let mut totals = IncomeExpense::default();
    for series in series {
        if series.is_active && series.cadence == Cadence::Monthly {
            totals.add(series.typical_amount_cents);
        }
    }
    totals
}

/// Estimates the variable spending from the latest `window_months` months that have any.
///
/// Spending is fixed if it matches a recurring expense by merchant and amount. This looks at the
/// past, so ended series and earlier price levels count: last year's rent was rent.
pub fn variable_monthly_spending(
    transactions: &[Transaction],
    series: &[RecurringSeries],
    window_months: usize,
) -> VariableSpending {
    let mut bills: BTreeMap<&str, Vec<&RecurringSeries>> = BTreeMap::new();
    for series in series
        .iter()
        .filter(|series| series.typical_amount_cents < 0)
    {
        bills.entry(&series.merchant_key).or_default().push(series);
    }
    let is_fixed = |transaction: &Transaction| {
        let counterparty = transaction.counterparty.as_deref();
        counterparty
            .and_then(|name| bills.get(merchant_key(name).as_str()))
            .is_some_and(|bills| {
                bills
                    .iter()
                    .any(|bill| bill.was_billed_at(transaction.amount_cents))
            })
    };

    let mut months: BTreeMap<YearMonth, i64> = BTreeMap::new();
    for transaction in transactions {
        if transaction.is_spending() && !is_fixed(transaction) {
            *months.entry(transaction.date.into()).or_default() -= transaction.amount_cents;
        }
    }
    let skipped = months.len().saturating_sub(window_months);
    let samples: Vec<f64> = months.into_values().skip(skipped).map(to_float).collect();
    mean_and_deviation(&samples)
}

fn mean_and_deviation(samples: &[f64]) -> VariableSpending {
    let sample_months = u32::try_from(samples.len()).unwrap_or(u32::MAX);
    if sample_months == 0 {
        return VariableSpending::default();
    }
    let count = f64::from(sample_months);
    let mean = samples.iter().sum::<f64>() / count;
    let squares: f64 = samples
        .iter()
        .map(|sample| (sample - mean) * (sample - mean))
        .sum();
    VariableSpending {
        mean_cents: round_to_cents(mean),
        std_dev_cents: round_to_cents((squares / count).sqrt()),
        sample_months,
    }
}

/// Rolls the net worth forward by the fixed items of `flows` minus the mean variable spending.
///
/// The range is one standard deviation of the variable spending so far. The months count as
/// independent, so their variances add up and the range grows with the square root of their number.
/// `None` if there is nothing to project.
pub fn project_balance(
    net_worth_cents: i64,
    flows: &[MonthlyFlow],
    variable: VariableSpending,
) -> Option<BalanceProjection> {
    let has_fixed_items = flows
        .iter()
        .any(|flow| flow.totals != IncomeExpense::default());
    if !has_fixed_items && variable.sample_months == 0 {
        return None;
    }
    let mut expected_cents = net_worth_cents;
    let points = (1_u32..)
        .zip(flows)
        .map(|(elapsed_months, flow)| {
            expected_cents += flow.totals.net_cents() - variable.mean_cents;
            let half_width =
                round_to_cents(to_float(variable.std_dev_cents) * f64::from(elapsed_months).sqrt());
            BalancePoint {
                month: flow.month,
                expected_cents,
                low_cents: expected_cents - half_width,
                high_cents: expected_cents + half_width,
            }
        })
        .collect();
    Some(BalanceProjection {
        start_cents: net_worth_cents,
        points,
    })
}
