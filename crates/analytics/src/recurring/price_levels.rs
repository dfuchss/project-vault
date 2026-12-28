//! Splits the transactions of one payer by amount and finds the price levels of a series.

use crate::{Transaction, month::days_between, numbers::median};

/// Transactions of one payer. Never empty where this module returns it.
pub(super) type Group<'a> = Vec<&'a Transaction>;

/// Whether an amount belongs to a series billed at `reference`: within 12.5 % or 2 €.
pub(crate) fn is_same_amount(amount_cents: i64, reference: i64) -> bool {
    is_within(amount_cents, reference, 8)
}

/// Whether an amount is still at the price `level`: within 4 % or 2 €. This is tighter than
/// [`is_same_amount`], so a rent increase of 5 % is a step while a utility bill may wobble.
fn is_same_level(amount_cents: i64, level: i64) -> bool {
    is_within(amount_cents, level, 25)
}

fn is_within(amount_cents: i64, reference: i64, divisor: i64) -> bool {
    (amount_cents - reference).abs() <= (reference.abs() / divisor).max(200)
}

pub(super) fn median_amount(group: &[&Transaction]) -> i64 {
    median(group.iter().map(|transaction| transaction.amount_cents))
}

pub(super) fn day_gaps(sorted: &[&Transaction]) -> Vec<i64> {
    sorted
        .windows(2)
        .map(|pair| days_between(pair[0].date, pair[1].date))
        .collect()
}

/// Splits one payer's transactions into its separate series, each in chronological order.
///
/// Clusters of similar amounts tell a salary from the same employer's bonuses. A price step beyond
/// the tolerance would split a series too, so clusters that follow one another are joined again.
/// A single transaction is an outlier, not a price level, and is never joined.
pub(super) fn separate_series<'a>(group: &[&'a Transaction]) -> Vec<Group<'a>> {
    let mut by_amount = group.to_vec();
    by_amount.sort_by_key(|transaction| transaction.amount_cents);
    let mut clusters = split_runs(&by_amount, is_same_amount);
    for cluster in &mut clusters {
        cluster.sort_by_key(|transaction| transaction.date);
    }
    let (mut candidates, singles): (Vec<_>, Vec<_>) =
        clusters.into_iter().partition(|cluster| cluster.len() >= 2);
    candidates.sort_by_key(|cluster| cluster[0].date);

    let mut chains: Vec<Vec<Group<'a>>> = Vec::new();
    for cluster in candidates {
        match chains.last_mut() {
            Some(chain) if chain.last().is_some_and(|open| continues(open, &cluster)) => {
                chain.push(cluster);
            }
            _ => chains.push(vec![cluster]),
        }
    }
    let joined = chains.into_iter().map(|chain| {
        let mut series = chain.concat();
        series.sort_by_key(|transaction| transaction.date);
        series
    });
    joined.chain(singles).collect()
}

/// Whether `next` looks like `previous` at a new price: same sign, no overlap in time (rent and
/// service charge to one landlord overlap) and a handover of at most three usual gaps.
fn continues(previous: &[&Transaction], next: &[&Transaction]) -> bool {
    let same_sign = (previous[0].amount_cents < 0) == (next[0].amount_cents < 0);
    let handover = days_between(previous[previous.len() - 1].date, next[0].date);
    let usual_gap = median(day_gaps(previous));
    same_sign && handover > 0 && handover <= usual_gap * 3
}

/// Splits a series into its price levels, oldest first; there is always at least one. A single odd
/// charge is dropped as an outlier, and neighbours that are at one level after that are merged.
pub(super) fn price_levels<'a>(sorted: &[&'a Transaction]) -> Vec<Group<'a>> {
    let mut levels: Vec<Group<'a>> = Vec::new();
    for run in split_runs(sorted, is_same_level) {
        if run.len() < 2 {
            continue;
        }
        match levels.last_mut() {
            Some(level) if is_same_level(median_amount(&run), median_amount(level)) => {
                level.extend(run);
            }
            _ => levels.push(run),
        }
    }
    if levels.is_empty() {
        levels.push(sorted.to_vec());
    }
    levels
}

/// Splits into runs: a transaction joins the current run if its amount `matches` the run's median.
fn split_runs<'a>(
    transactions: &[&'a Transaction],
    matches: fn(i64, i64) -> bool,
) -> Vec<Group<'a>> {
    let mut runs: Vec<Group<'a>> = Vec::new();
    for &transaction in transactions {
        match runs.last_mut() {
            Some(run) if matches(transaction.amount_cents, median_amount(run)) => {
                run.push(transaction);
            }
            _ => runs.push(vec![transaction]),
        }
    }
    runs
}
