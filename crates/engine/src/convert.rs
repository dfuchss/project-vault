//! Conversions between the types of the backend crates and those of the UI.

use std::path::Path;

use jiff::civil::Date;
use vault_analytics::YearMonth;
use vault_protocol::{
    CalendarDate, CalendarMonth, CategoryView, ImportBatchView, Period, ProfileView,
    StatementCheck, TransactionRow,
};
use vault_store::{BatchKind, Category, ImportBatch, Profile, Transaction};

pub(crate) fn calendar_date(date: Date) -> CalendarDate {
    CalendarDate::new(date.year(), date.month(), date.day()).expect("the date exists")
}

pub(crate) fn calendar_month(month: YearMonth) -> CalendarMonth {
    CalendarMonth::new(month.year(), month.month()).expect("the month exists")
}

pub(crate) fn civil_date(date: CalendarDate) -> Date {
    Date::new(date.year(), date.month(), date.day()).expect("the date exists")
}

pub(crate) fn analytics_period(period: Period) -> vault_analytics::Period {
    use vault_analytics::Period as Analytics;
    match period {
        Period::AllTime => Analytics::AllTime,
        Period::Last3Months => Analytics::Last3Months,
        Period::Last6Months => Analytics::Last6Months,
        Period::Last12Months => Analytics::Last12Months,
        Period::YearToDate => Analytics::YearToDate,
        Period::Year(year) => Analytics::Year(year),
        Period::Month(month) => {
            Analytics::Month(YearMonth::new(month.year(), month.month()).expect("the month exists"))
        }
        Period::Custom { from, to } => Analytics::Custom {
            from: from.map(civil_date),
            to: to.map(civil_date),
        },
    }
}

pub(crate) fn protocol_period(period: vault_analytics::Period) -> Period {
    use vault_analytics::Period as Analytics;
    match period {
        Analytics::AllTime => Period::AllTime,
        Analytics::Last3Months => Period::Last3Months,
        Analytics::Last6Months => Period::Last6Months,
        Analytics::Last12Months => Period::Last12Months,
        Analytics::YearToDate => Period::YearToDate,
        Analytics::Year(year) => Period::Year(year),
        Analytics::Month(month) => Period::Month(calendar_month(month)),
        Analytics::Custom { from, to } => Period::Custom {
            from: from.map(calendar_date),
            to: to.map(calendar_date),
        },
    }
}

pub(crate) fn transaction_row(transaction: Transaction) -> TransactionRow {
    TransactionRow {
        id: transaction.id,
        account_id: transaction.account_id,
        booking_date: calendar_date(transaction.booking_date),
        value_date: transaction.value_date.map(calendar_date),
        amount_cents: transaction.amount_cents,
        counterparty: transaction.counterparty,
        purpose: transaction.purpose,
        booking_type: transaction.booking_type,
        category_id: transaction.category_id,
        suggested_category_id: transaction.suggested_category_id,
    }
}

pub(crate) fn category_view(category: Category) -> CategoryView {
    CategoryView {
        id: category.id,
        name: category.name,
        kind: category.kind,
        color: category.color,
        enabled: category.enabled,
    }
}

pub(crate) fn profile_view(profile: Profile) -> ProfileView {
    ProfileView {
        id: profile.id,
        name: profile.name,
        color: profile.color,
    }
}

pub(crate) fn batch_view(batch: ImportBatch) -> ImportBatchView {
    ImportBatchView {
        check: batch_check(&batch),
        valuation_date: batch.valuation_date.map(calendar_date),
        id: batch.id,
        source_name: batch.source_name,
        statement_number: batch.statement_number,
        period_start: batch.period_start.map(calendar_date),
        period_end: batch.period_end.map(calendar_date),
        imported_at: batch.imported_at,
        item_count: batch.item_count,
    }
}

/// A vault only stores whether the check passed. That it could not run follows from what the
/// source lacks: the closing balance, or the opening balance, which no CSV export states.
fn batch_check(batch: &ImportBatch) -> Option<StatementCheck> {
    let is_csv = Path::new(&batch.source_name)
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("csv"));
    let is_transactions = batch.kind == Some(BatchKind::Transactions);
    if batch.kind == Some(BatchKind::Live) {
        None
    } else if batch.reconciled {
        Some(StatementCheck::Passed)
    } else if batch.end_balance_cents.is_none() || (is_csv && is_transactions) {
        Some(StatementCheck::NotVerifiable)
    } else {
        Some(StatementCheck::Failed)
    }
}

/// A row count of the vault, which is never negative.
pub(crate) fn count(rows: i64) -> usize {
    usize::try_from(rows).unwrap_or_default()
}
