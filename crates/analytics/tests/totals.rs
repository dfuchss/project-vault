//! The aggregations: totals, spending by category and monthly cash flow.

mod common;

use common::{categorized, date};
use vault_analytics::{
    CategoryTotal, Transaction, income_expense, monthly_cashflow, spending_by_category,
};
use vault_protocol::CategoryKind::{Expense, Income, Transfer};

fn data() -> Vec<Transaction> {
    vec![
        categorized(342_500, "2026-07-05", "cat-income", Income),
        categorized(-6_400, "2026-07-05", "cat-groceries", Expense),
        categorized(-3_100, "2026-07-05", "cat-groceries", Expense),
        categorized(-1_250, "2026-08-03", "cat-fuel", Expense),
        categorized(-8_450, "2026-07-05", "cat-transfers", Transfer),
        common::transaction(-740, date("2026-08-03"), ""),
    ]
}

#[test]
fn income_and_expense_exclude_transfers_and_use_the_sign() {
    let totals = income_expense(&data());
    assert_eq!(totals.income_cents, 342_500);
    assert_eq!(totals.expense_cents, 11_490);
    assert_eq!(totals.net_cents(), 331_010);
}

#[test]
fn spending_by_category_is_ranked_and_includes_uncategorized() {
    let total = |category_id: Option<&str>, amount_cents| CategoryTotal {
        category_id: category_id.map(str::to_owned),
        amount_cents,
    };
    let expected = [
        total(Some("cat-groceries"), 9_500),
        total(Some("cat-fuel"), 1_250),
        total(None, 740),
    ];
    assert_eq!(spending_by_category(&data()), expected);
}

#[test]
fn monthly_cashflow_groups_by_month() {
    let months: Vec<_> = monthly_cashflow(&data())
        .iter()
        .map(|flow| {
            let totals = flow.totals;
            (
                flow.month.to_string(),
                totals.income_cents,
                totals.expense_cents,
            )
        })
        .collect();
    let expected = [
        ("2026-07".to_owned(), 342_500, 9_500),
        ("2026-08".to_owned(), 0, 1_990),
    ];
    assert_eq!(months, expected);
}
