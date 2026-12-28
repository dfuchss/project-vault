use std::collections::BTreeMap;

use crate::{IncomeExpense, Period, Transaction, YearMonth};

/// The built-in category of paychecks.
pub const SALARY_CATEGORY_ID: &str = "cat-salary";

/// The income and net to show for a period.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayedIncome {
    pub income_cents: i64,
    pub net_cents: i64,
    /// Whether the income, and so the net, is only expected.
    pub is_expected: bool,
}

/// The income of a period with the given `totals`. A single month without any income yet shows
/// the salary of the latest earlier month that had one. `transactions` is the full history.
pub fn displayed_income(
    transactions: &[Transaction],
    period: &Period,
    totals: IncomeExpense,
) -> DisplayedIncome {
    let expected = match *period {
        Period::Month(month) if totals.income_cents == 0 => last_salary(transactions, month),
        _ => None,
    };
    let income_cents = expected.unwrap_or(totals.income_cents);
    DisplayedIncome {
        income_cents,
        net_cents: income_cents - totals.expense_cents,
        is_expected: expected.is_some(),
    }
}

/// The salary of the latest month before `month` that had one.
fn last_salary(transactions: &[Transaction], month: YearMonth) -> Option<i64> {
    let mut salaries: BTreeMap<YearMonth, i64> = BTreeMap::new();
    for transaction in transactions {
        let is_salary = transaction.category_id.as_deref() == Some(SALARY_CATEGORY_ID);
        if is_salary && transaction.amount_cents > 0 {
            *salaries.entry(transaction.date.into()).or_default() += transaction.amount_cents;
        }
    }
    let (_, salary) = salaries.range(..month).next_back()?;
    Some(*salary)
}
