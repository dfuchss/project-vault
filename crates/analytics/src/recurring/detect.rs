use std::cmp::Reverse;

use indexmap::IndexMap;
use jiff::civil::Date;

use super::{
    AmountChange, Cadence, RecurringSeries, approximate_days, overdue_after_days,
    price_levels::{day_gaps, median_amount, price_levels, separate_series},
};
use crate::{
    Transaction, merchant_key,
    month::{days_between, plus_days, plus_months},
    numbers::{median, most_frequent},
};

/// The usual minimum number of occurrences of a series.
pub const MIN_OCCURRENCES: usize = 3;

/// Detects the recurring series, running ones first, then by amount.
///
/// `as_of` is the day that decides whether a series is still running. It is limited to the newest
/// transaction: statements are imported by hand, and a late import must not end every series.
pub fn detect(
    transactions: &[Transaction],
    min_occurrences: usize,
    as_of: Option<Date>,
) -> Vec<RecurringSeries> {
    let Some(data_end) = transactions
        .iter()
        .map(|transaction| transaction.date)
        .max()
    else {
        return Vec::new();
    };
    let reference = as_of.map_or(data_end, |date| date.min(data_end));

    let mut payers: IndexMap<String, Vec<&Transaction>> = IndexMap::new();
    for transaction in transactions {
        if transaction.is_transfer() {
            continue;
        }
        if let Some(counterparty) = transaction.named_counterparty() {
            let payer = payers.entry(merchant_key(counterparty)).or_default();
            payer.push(transaction);
        }
    }
    let mut series: Vec<RecurringSeries> = payers
        .iter()
        .flat_map(|(key, payer)| {
            separate_series(payer)
                .into_iter()
                .filter(|occurrences| occurrences.len() >= min_occurrences)
                .filter_map(move |occurrences| series_of(key, &occurrences, reference))
        })
        .collect();
    sort_for_listing(&mut series);
    series
}

/// Running series first, then the biggest amounts.
pub(crate) fn sort_for_listing(series: &mut [RecurringSeries]) {
    series.sort_by_key(|series| Reverse((series.is_active, series.typical_amount_cents.abs())));
}

/// Builds the series of chronological `occurrences`, unless they have no regular cadence.
fn series_of(key: &str, occurrences: &[&Transaction], reference: Date) -> Option<RecurringSeries> {
    let cadence = regular_cadence(&day_gaps(occurrences))?;
    let last = occurrences.last()?;
    let is_active = days_between(last.date, reference) <= i64::from(overdue_after_days(cadence));

    let levels = price_levels(occurrences);
    let (current, earlier) = levels.split_last()?;
    let typical_amount_cents = current_amount(current, cadence);
    Some(RecurringSeries {
        merchant_key: key.to_owned(),
        label: last.counterparty.clone()?,
        category_id: most_frequent(
            occurrences
                .iter()
                .filter_map(|transaction| transaction.category_id.as_ref()),
        )
        .cloned(),
        cadence,
        typical_amount_cents,
        last_date: last.date,
        next_expected_date: next_date(last.date, cadence, is_active.then_some(reference)),
        occurrences: occurrences.len(),
        is_active,
        amount_change: earlier.last().map(|previous| AmountChange {
            previous_cents: median_amount(previous),
            current_cents: typical_amount_cents,
            since: current[0].date,
        }),
        levels_cents: levels
            .iter()
            .rev()
            .map(|level| median_amount(level))
            .collect(),
    })
}

/// The cadence of the median gap, if most of the gaps have it too. The median alone may land in a
/// cadence by chance, for example for the many merchants behind "PAYPAL".
fn regular_cadence(gaps: &[i64]) -> Option<Cadence> {
    if gaps.len() < 2 {
        return None;
    }
    let cadence = cadence_of_gap(median(gaps.iter().copied()))?;
    let matching = gaps
        .iter()
        .filter(|&&gap| cadence_of_gap(gap) == Some(cadence))
        .count();
    (matching * 2 > gaps.len()).then_some(cadence)
}

fn cadence_of_gap(days: i64) -> Option<Cadence> {
    match days {
        24..=38 => Some(Cadence::Monthly),
        80..=100 => Some(Cadence::Quarterly),
        350..=380 => Some(Cadence::Yearly),
        _ => None,
    }
}

/// The next occurrence after `last`. For a running series that is the first one not before
/// `reference`. The months are added one by one: 31 Jan, 28 Feb, 28 Mar.
fn next_date(last: Date, cadence: Cadence, reference: Option<Date>) -> Date {
    let mut next = plus_months(last, cadence.months());
    while reference.is_some_and(|reference| next < reference) {
        next = plus_months(next, cadence.months());
    }
    next
}

/// The median of the level's last three periods, but of at least three transactions. A series that
/// creeps up by a percent a year thereby follows the present.
fn current_amount(level: &[&Transaction], cadence: Cadence) -> i64 {
    let Some(last) = level.last() else {
        return 0;
    };
    let cutoff = plus_days(last.date, -3 * approximate_days(cadence));
    let recent = level
        .iter()
        .filter(|transaction| transaction.date >= cutoff)
        .count();
    median_amount(&level[level.len().saturating_sub(recent.max(3))..])
}
