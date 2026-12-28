//! Sums over transactions. Transfers are excluded everywhere. The sign decides between income and
//! expense, so transactions without a category count too.

use std::{cmp::Reverse, collections::BTreeMap};

use indexmap::IndexMap;

use crate::{Transaction, YearMonth};

/// Both amounts are positive.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct IncomeExpense {
    pub income_cents: i64,
    pub expense_cents: i64,
}

impl IncomeExpense {
    pub fn net_cents(self) -> i64 {
        self.income_cents - self.expense_cents
    }

    /// Adds a signed amount to the side it belongs to.
    pub(crate) fn add(&mut self, amount_cents: i64) {
        if amount_cents >= 0 {
            self.income_cents += amount_cents;
        } else {
            self.expense_cents -= amount_cents;
        }
    }
}

/// The spending of a category as a positive amount; without an id it is the uncategorized spending.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoryTotal {
    pub category_id: Option<String>,
    pub amount_cents: i64,
}

/// The actual or projected totals of one month.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonthlyFlow {
    pub month: YearMonth,
    pub totals: IncomeExpense,
}

pub fn income_expense<'a>(
    transactions: impl IntoIterator<Item = &'a Transaction>,
) -> IncomeExpense {
    let mut totals = IncomeExpense::default();
    for transaction in transactions {
        if !transaction.is_transfer() {
            totals.add(transaction.amount_cents);
        }
    }
    totals
}

/// The spending per category, biggest first.
pub fn spending_by_category<'a>(
    transactions: impl IntoIterator<Item = &'a Transaction>,
) -> Vec<CategoryTotal> {
    let mut spending: IndexMap<Option<&str>, i64> = IndexMap::new();
    for transaction in transactions {
        if transaction.is_spending() {
            *spending
                .entry(transaction.category_id.as_deref())
                .or_default() -= transaction.amount_cents;
        }
    }
    let mut totals: Vec<CategoryTotal> = spending
        .into_iter()
        .map(|(category_id, amount_cents)| CategoryTotal {
            category_id: category_id.map(str::to_owned),
            amount_cents,
        })
        .collect();
    totals.sort_by_key(|total| Reverse(total.amount_cents));
    totals
}

/// The totals of every month with transactions, in chronological order.
pub fn monthly_cashflow<'a>(
    transactions: impl IntoIterator<Item = &'a Transaction>,
) -> Vec<MonthlyFlow> {
    let mut months: BTreeMap<YearMonth, IncomeExpense> = BTreeMap::new();
    for transaction in transactions {
        if !transaction.is_transfer() {
            months
                .entry(transaction.date.into())
                .or_default()
                .add(transaction.amount_cents);
        }
    }
    months
        .into_iter()
        .map(|(month, totals)| MonthlyFlow { month, totals })
        .collect()
}
