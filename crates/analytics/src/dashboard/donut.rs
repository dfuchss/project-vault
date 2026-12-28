use std::cmp::Reverse;

use crate::{CategoryTotal, Transaction};

/// The usual number of slices.
pub const DONUT_SLICES: usize = 8;

/// A slice of the spending donut: one category, or the remainder that merges the small ones.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DonutSlice {
    /// `None` stands for the uncategorized spending.
    pub category_ids: Vec<Option<String>>,
    pub amount_cents: i64,
}

impl DonutSlice {
    /// Whether this is the merged remainder.
    pub fn is_other(&self) -> bool {
        self.category_ids.len() > 1
    }
}

/// Turns the totals into at most `max_slices` (two or more) slices, biggest first. The last one
/// merges what is left, so the slices always add up to the full spending.
pub fn donut_slices(totals: &[CategoryTotal], max_slices: usize) -> Vec<DonutSlice> {
    assert!(
        max_slices >= 2,
        "a donut needs room for one category plus the remainder"
    );
    let mut ranked: Vec<&CategoryTotal> = totals.iter().collect();
    ranked.sort_by_key(|total| Reverse(total.amount_cents));
    let single_slices = if ranked.len() <= max_slices {
        ranked.len()
    } else {
        max_slices - 1
    };
    let (head, tail) = ranked.split_at(single_slices);
    let mut slices: Vec<DonutSlice> = head.iter().map(|total| merge(&[total])).collect();
    if !tail.is_empty() {
        slices.push(merge(tail));
    }
    slices
}

fn merge(totals: &[&CategoryTotal]) -> DonutSlice {
    DonutSlice {
        category_ids: totals
            .iter()
            .map(|total| total.category_id.clone())
            .collect(),
        amount_cents: totals.iter().map(|total| total.amount_cents).sum(),
    }
}

/// The transactions behind a slice: the spending of its categories, biggest first, then newest.
pub fn spending_rows<'a>(
    transactions: impl IntoIterator<Item = &'a Transaction>,
    category_ids: &[Option<String>],
) -> Vec<&'a Transaction> {
    let mut rows: Vec<&Transaction> = transactions
        .into_iter()
        .filter(|row| row.is_spending() && category_ids.contains(&row.category_id))
        .collect();
    rows.sort_by_key(|row| (row.amount_cents, Reverse(row.date)));
    rows
}
