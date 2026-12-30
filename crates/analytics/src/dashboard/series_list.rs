//! The list of recurring series: what was detected, changed by the user's overrides and additions.

use std::{cmp::Reverse, collections::BTreeMap};

use indexmap::IndexMap;
use jiff::civil::Date;

use crate::{
    Cadence, RecurringSeries, Transaction, merchant_key,
    month::plus_months,
    numbers::{median, most_frequent},
    recurring::sort_for_listing,
};

/// Marks the keys of series added by the user. Detected keys are upper case and never have it.
const MANUAL_KEY_PREFIX: &str = "manual:";

/// How the user changed a detected series.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SeriesOverride {
    pub label: Option<String>,
    pub is_hidden: bool,
}

/// The stored overrides by merchant key.
pub type SeriesOverrides = BTreeMap<String, SeriesOverride>;

/// A series the user added.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManualSeries {
    pub id: String,
    pub label: String,
    pub category_id: Option<String>,
    pub cadence: Cadence,
    pub amount_cents: i64,
    pub next_date: Date,
}

impl From<&ManualSeries> for RecurringSeries {
    fn from(manual: &ManualSeries) -> Self {
        Self {
            merchant_key: format!("{MANUAL_KEY_PREFIX}{}", manual.id),
            label: manual.label.clone(),
            category_id: manual.category_id.clone(),
            cadence: manual.cadence,
            typical_amount_cents: manual.amount_cents,
            last_date: plus_months(manual.next_date, -manual.cadence.months()),
            next_expected_date: manual.next_date,
            occurrences: 0,
            is_active: true,
            amount_change: None,
            levels_cents: Vec::new(),
        }
    }
}

impl RecurringSeries {
    /// The [`ManualSeries::id`] of a series the user added.
    pub fn manual_id(&self) -> Option<&str> {
        self.merchant_key.strip_prefix(MANUAL_KEY_PREFIX)
    }

    /// The merchant key of the series' payments. One the user added is found by its label.
    pub(crate) fn payer_key(&self) -> String {
        match self.manual_id() {
            Some(_) => merchant_key(&self.label),
            None => self.merchant_key.clone(),
        }
    }

    /// A running series always, an ended one until it is forgettable.
    fn is_worth_listing(&self, today: Date) -> bool {
        self.is_active || today < self.forgettable_after()
    }
}

/// The series to list and to project: the detected ones that are not hidden plus those the user
/// added, running ones first, then by amount.
pub fn listed_series(
    detected: &[RecurringSeries],
    overrides: &SeriesOverrides,
    manual: &[ManualSeries],
    today: Date,
) -> Vec<RecurringSeries> {
    let mut listed = detected_series(detected, overrides, today, false);
    listed.extend(manual.iter().map(RecurringSeries::from));
    sort_for_listing(&mut listed);
    listed
}

/// The detected series the user has hidden, in the order of [`listed_series`]. An ended one drops
/// out here at the same time as it would there.
pub fn hidden_series(
    detected: &[RecurringSeries],
    overrides: &SeriesOverrides,
    today: Date,
) -> Vec<RecurringSeries> {
    let mut hidden = detected_series(detected, overrides, today, true);
    sort_for_listing(&mut hidden);
    hidden
}

fn detected_series(
    detected: &[RecurringSeries],
    overrides: &SeriesOverrides,
    today: Date,
    hidden: bool,
) -> Vec<RecurringSeries> {
    let is_hidden = |series: &RecurringSeries| {
        overrides
            .get(&series.merchant_key)
            .is_some_and(|change| change.is_hidden)
    };
    detected
        .iter()
        .filter(|series| is_hidden(series) == hidden && series.is_worth_listing(today))
        .cloned()
        .collect()
}

/// The name to show: the user's own one, else the series' label.
pub fn display_label<'a>(series: &'a RecurringSeries, overrides: &'a SeriesOverrides) -> &'a str {
    overrides
        .get(&series.merchant_key)
        .and_then(|change| change.label.as_deref())
        .unwrap_or(&series.label)
}

/// A counterparty the user can base an own series on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeriesCandidate {
    pub merchant_key: String,
    pub label: String,
    /// The median of its transactions.
    pub amount_cents: i64,
    pub last_date: Date,
    pub category_id: Option<String>,
    pub transactions: usize,
}

/// The counterparties without a running detected series, biggest amount first. Those of an ended
/// series are offered again, so that the user can overrule the detection.
pub fn manual_series_candidates(
    transactions: &[Transaction],
    detected: &[RecurringSeries],
) -> Vec<SeriesCandidate> {
    let mut merchants: IndexMap<String, Vec<&Transaction>> = IndexMap::new();
    for transaction in transactions {
        if let Some(counterparty) = transaction.named_counterparty() {
            let merchant = merchants.entry(merchant_key(counterparty)).or_default();
            merchant.push(transaction);
        }
    }
    let is_running = |key: &str| {
        detected
            .iter()
            .any(|series| series.is_active && series.merchant_key == key)
    };
    let mut candidates: Vec<SeriesCandidate> = merchants
        .into_iter()
        .filter(|(key, _)| !is_running(key))
        .filter_map(|(key, group)| candidate(key, &group))
        .collect();
    candidates.sort_by_key(|candidate| Reverse(candidate.amount_cents.abs()));
    candidates
}

fn candidate(merchant_key: String, group: &[&Transaction]) -> Option<SeriesCandidate> {
    // `max_by_key` returns the last of several transactions on the newest day.
    let last = group.iter().max_by_key(|transaction| transaction.date)?;
    let categories = group
        .iter()
        .filter_map(|transaction| transaction.category_id.as_ref());
    Some(SeriesCandidate {
        merchant_key,
        label: last.counterparty.clone()?,
        amount_cents: median(group.iter().map(|transaction| transaction.amount_cents)),
        last_date: last.date,
        category_id: most_frequent(categories).cloned(),
        transactions: group.len(),
    })
}
