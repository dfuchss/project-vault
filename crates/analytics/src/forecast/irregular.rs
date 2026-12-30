//! The irregular income and spending: every cash movement that no series explains.

use std::{cmp::Reverse, collections::BTreeMap};

use jiff::civil::Date;

use crate::{
    IncomeExpense, RecurringSeries, Transaction, YearMonth, merchant_key,
    month::days_between,
    numbers::{median, round_to_cents, to_float},
    recurring::is_one_period,
};

/// The estimate uses the latest full months up to this number.
const SAMPLE_MONTHS: i32 = 12;
/// A month this much older than another counts half as much.
const HALF_LIFE_MONTHS: f64 = 6.0;
/// Fewer months say too little about how much they differ.
const MIN_SPREAD_MONTHS: u32 = 3;
/// Months further than this from the median are extreme, in standard deviations.
const EXTREME_DEVIATIONS: f64 = 3.0;
/// The standard deviation of normally distributed values with a median absolute deviation of 1.
const DEVIATION_PER_MAD: f64 = 1.4826;
/// The 90 % quantiles of Student's t distribution for 1 to 11 degrees of freedom. An 80 % range
/// leaves out 10 % on either side.
const RANGE_QUANTILES: [f64; 11] = [
    3.078, 1.886, 1.638, 1.533, 1.476, 1.440, 1.415, 1.397, 1.383, 1.372, 1.363,
];

/// The irregular income and spending of a usual month.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IrregularCashFlow {
    pub totals: IncomeExpense,
    /// How many full months it is estimated from.
    pub sample_months: u32,
    /// `None` with fewer than three months.
    pub spread: Option<Spread>,
}

/// How much the irregular net differs between the months.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spread {
    pub std_dev_cents: i64,
    /// The number of equally weighted months that would be worth as much as the weighted ones.
    pub effective_months: f64,
}

impl Spread {
    /// Half the width of the 80 % range after `elapsed_months`: the months differ from the mean,
    /// and the mean is itself only an estimate, which is wrong in the same direction every month.
    pub(super) fn half_width_cents(self, elapsed_months: f64) -> i64 {
        let variance = elapsed_months + elapsed_months * elapsed_months / self.effective_months;
        round_to_cents(self.range_quantile() * to_float(self.std_dev_cents) * variance.sqrt())
    }

    fn range_quantile(self) -> f64 {
        (2_u8..)
            .zip(RANGE_QUANTILES)
            .take_while(|&(months, _)| f64::from(months) <= self.effective_months.round())
            .last()
            .map_or(RANGE_QUANTILES[0], |(_, quantile)| quantile)
    }
}

/// The full months of the data, first and last.
type CoveredMonths = (YearMonth, YearMonth);

/// The months that the data covers from the first to the last day. The account with the highest
/// turnover decides: before its first transaction, a credit card alone does not show a whole month.
pub(super) fn covered_months(
    transactions: &[Transaction],
    data_end: Date,
) -> Option<CoveredMonths> {
    let mut accounts: BTreeMap<&str, Vec<&Transaction>> = BTreeMap::new();
    for transaction in transactions {
        let account = accounts.entry(&transaction.account_id).or_default();
        account.push(transaction);
    }
    let turnover = |account: &Vec<&Transaction>| -> i64 {
        let own = account
            .iter()
            .filter(|transaction| !transaction.is_transfer());
        own.map(|transaction| transaction.amount_cents.abs()).sum()
    };
    let main_account = accounts
        .into_values()
        .min_by_key(|account| Reverse(turnover(account)))?;
    let dates = main_account.iter().map(|transaction| transaction.date);
    let (oldest, newest) = (dates.clone().min()?, dates.max()?.min(data_end));

    let mut first = YearMonth::from(oldest);
    if oldest != first.first_day() {
        first = first.plus_months(1);
    }
    let mut last = YearMonth::from(newest);
    if newest != last.last_day() {
        last = last.plus_months(-1);
    }
    (first <= last).then_some((first, last))
}

/// A payment of a series and the part of it that belongs to the series.
#[derive(Debug, Clone, Copy)]
struct Payment {
    date: Date,
    index: usize,
    amount_cents: i64,
}

/// The transactions without the transfers, also by payer.
pub(super) struct CashMovements<'a> {
    /// Chronological.
    movements: Vec<&'a Transaction>,
    by_payer: BTreeMap<String, Vec<usize>>,
}

impl<'a> CashMovements<'a> {
    pub(super) fn new(transactions: &'a [Transaction]) -> Self {
        let mut movements: Vec<&Transaction> = transactions
            .iter()
            .filter(|transaction| !transaction.is_transfer())
            .collect();
        movements.sort_by_key(|transaction| transaction.date);
        let mut by_payer: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (index, movement) in movements.iter().enumerate() {
            if let Some(counterparty) = movement.named_counterparty() {
                let payer = by_payer.entry(merchant_key(counterparty)).or_default();
                payer.push(index);
            }
        }
        Self {
            movements,
            by_payer,
        }
    }

    /// When a series was last paid.
    pub(super) fn last_payment(&self, series: &RecurringSeries) -> Option<Date> {
        let payments = self.payments_of(series).into_iter();
        let payments = payments.chain(self.payments_with_a_bonus(series, &self.amounts()));
        payments.map(|payment| payment.date).max()
    }

    fn amounts(&self) -> Vec<i64> {
        let movements = self.movements.iter();
        movements.map(|movement| movement.amount_cents).collect()
    }

    /// The payments of a series at any of its price levels, chronological.
    fn payments_of(&self, series: &RecurringSeries) -> Vec<Payment> {
        self.of_payer(series)
            .filter(|&(_, amount_cents)| series.was_billed_at(amount_cents))
            .map(|(index, amount_cents)| self.payment(index, amount_cents))
            .collect()
    }

    /// What the `explained` series leave of the movements, chronological.
    pub(super) fn irregular(&self, explained: &[&RecurringSeries]) -> Vec<(YearMonth, i64)> {
        let mut rest = self.amounts();
        for series in explained {
            for payment in self.payments_of(series) {
                rest[payment.index] = 0;
            }
        }
        for series in explained {
            for payment in self.payments_with_a_bonus(series, &rest) {
                rest[payment.index] -= payment.amount_cents;
            }
        }
        let months = self.movements.iter().map(|movement| movement.date.into());
        months.zip(rest).collect()
    }

    /// The larger payments of an income series that stand in for a missing regular one, such as a
    /// salary with a bonus on top. A bonus paid besides the salary is not among them.
    fn payments_with_a_bonus(&self, series: &RecurringSeries, rest: &[i64]) -> Vec<Payment> {
        let mut with_a_bonus = Vec::new();
        if series.typical_amount_cents <= 0 {
            return with_a_bonus;
        }
        let mut paid = self.payments_of(series);
        for (index, _) in self.of_payer(series) {
            let date = self.movements[index].date;
            let distance = |payment: &&Payment| days_between(payment.date, date).abs();
            let Some(nearest) = paid.iter().min_by_key(distance) else {
                break;
            };
            let is_due = is_one_period(distance(&nearest), series.cadence);
            if is_due && rest[index] >= nearest.amount_cents {
                let payment = self.payment(index, nearest.amount_cents);
                paid.push(payment);
                with_a_bonus.push(payment);
            }
        }
        with_a_bonus
    }

    fn of_payer(&self, series: &RecurringSeries) -> impl Iterator<Item = (usize, i64)> {
        let payer = self.by_payer.get(&series.payer_key());
        payer
            .into_iter()
            .flatten()
            .map(|&index| (index, self.movements[index].amount_cents))
    }

    fn payment(&self, index: usize, amount_cents: i64) -> Payment {
        Payment {
            date: self.movements[index].date,
            index,
            amount_cents,
        }
    }
}

/// The irregular income and spending of one month.
#[derive(Debug, Clone, Copy)]
struct Sample {
    totals: IncomeExpense,
    weight: f64,
}

impl Sample {
    /// Limits the net to `lowest..=highest` by taking the excess from the side that caused it.
    fn limited(self, lowest: i64, highest: i64) -> IncomeExpense {
        let mut totals = self.totals;
        let excess = totals.net_cents() - totals.net_cents().clamp(lowest, highest);
        let from_income = excess.clamp(0, totals.income_cents);
        let from_expense = (-excess).clamp(0, totals.expense_cents);
        totals.income_cents -= from_income;
        totals.expense_cents -= from_expense;
        // What the side cannot give counts on the other one.
        totals.add(from_income - from_expense - excess);
        totals
    }
}

impl IrregularCashFlow {
    /// Averages the latest of the `covered` months; those without any movement count as zero.
    pub(super) fn estimate(movements: &[(YearMonth, i64)], covered: CoveredMonths) -> Self {
        let samples = samples(movements, covered);
        let nets = || samples.iter().map(|sample| sample.totals.net_cents());
        let middle = median(nets());
        let deviation = to_float(median(nets().map(|net| (net - middle).abs())));
        let limit = round_to_cents(EXTREME_DEVIATIONS * DEVIATION_PER_MAD * deviation);
        // No limit if most months are equal: that says nothing about how far the others may be off.
        let limited: Vec<(f64, IncomeExpense)> = samples
            .iter()
            .map(|sample| {
                let totals = if limit == 0 {
                    sample.totals
                } else {
                    sample.limited(middle - limit, middle + limit)
                };
                (sample.weight, totals)
            })
            .collect();
        let mean = |side: fn(&IncomeExpense) -> i64| {
            let values = limited
                .iter()
                .map(|(weight, totals)| (*weight, to_float(side(totals))));
            round_to_cents(weighted_mean(values))
        };
        let sample_months = u32::try_from(samples.len()).unwrap_or(u32::MAX);
        Self {
            totals: IncomeExpense {
                income_cents: mean(|totals| totals.income_cents),
                expense_cents: mean(|totals| totals.expense_cents),
            },
            sample_months,
            spread: (sample_months >= MIN_SPREAD_MONTHS).then(|| spread(&samples)),
        }
    }
}

fn samples(movements: &[(YearMonth, i64)], (first, last): CoveredMonths) -> Vec<Sample> {
    let count = (first.months_until(last) + 1).min(SAMPLE_MONTHS);
    let mut samples: BTreeMap<YearMonth, Sample> = (0..count)
        .map(|age| {
            let sample = Sample {
                totals: IncomeExpense::default(),
                weight: 0.5_f64.powf(f64::from(age) / HALF_LIFE_MONTHS),
            };
            (last.plus_months(-age), sample)
        })
        .collect();
    for (month, amount_cents) in movements {
        if let Some(sample) = samples.get_mut(month) {
            sample.totals.add(*amount_cents);
        }
    }
    samples.into_values().collect()
}

/// The spread of the months as they were, the extreme ones included: the range has to allow for
/// another one.
fn spread(samples: &[Sample]) -> Spread {
    let nets = || {
        samples
            .iter()
            .map(|sample| (sample.weight, to_float(sample.totals.net_cents())))
    };
    let mean = weighted_mean(nets());
    let variance = weighted_mean(nets().map(|(weight, net)| (weight, (net - mean).powi(2))));
    let weights: f64 = samples.iter().map(|sample| sample.weight).sum();
    let squares: f64 = samples.iter().map(|sample| sample.weight.powi(2)).sum();
    let effective_months = weights * weights / squares;
    Spread {
        // The sample variance: the months are nearer to their own mean than to the true one.
        std_dev_cents: round_to_cents(
            (variance * effective_months / (effective_months - 1.0)).sqrt(),
        ),
        effective_months,
    }
}

/// The mean of (weight, value) pairs.
fn weighted_mean(values: impl Iterator<Item = (f64, f64)>) -> f64 {
    let (weights, sum) = values.fold((0.0, 0.0), |(weights, sum), (weight, value)| {
        (weights + weight, sum + weight * value)
    });
    sum / weights
}
