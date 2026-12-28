//! The dashboard logic: the Kotlin `DashboardModelTest`, and hand-calculated cases for what the
//! Kotlin app computes inside its composables, where no golden data can be taken from.

// The lint exception for tests does not cover their helper functions.
#![allow(clippy::unwrap_used)]

mod common;

use std::collections::BTreeMap;

use common::{categorized, date, monthly, series, transaction};
use vault_analytics::{
    BalancePoint, Cadence, CategoryTotal, DONUT_SLICES, DateRange, IncomeExpense, ManualSeries,
    MonthlyFlow, Period, RecurringSeries, SALARY_CATEGORY_ID, SeriesOverride, Transaction,
    VariableSpending, YearMonth, display_label, displayed_income, donut_slices, forecast,
    forecast_start, hidden_series, income_expense, listed_series, manual_series_candidates,
    months_with_data, project_balance, spending_by_category, spending_rows, years_with_data,
};
use vault_protocol::CategoryKind::{Expense, Income, Transfer};

fn range(from: &str, to: &str) -> DateRange {
    DateRange {
        from: Some(date(from)),
        to: Some(date(to)),
    }
}

fn month(year: i16, month: i8) -> YearMonth {
    YearMonth::new(year, month).unwrap()
}

// Periods

#[test]
fn all_time_filters_nothing() {
    let all_time = Period::AllTime.resolve(date("2026-03-15"));
    assert_eq!(all_time, DateRange::default());
    assert!(all_time.contains(date("2001-01-01")) && all_time.contains(date("2030-12-31")));
}

#[test]
fn rolling_windows_are_whole_calendar_months() {
    let today = date("2026-03-31");
    let expected = [
        (Period::Last3Months, "2026-01-01"),
        (Period::Last6Months, "2025-10-01"),
        (Period::Last12Months, "2025-04-01"),
    ];
    for (period, from) in expected {
        assert_eq!(period.resolve(today), range(from, "2026-03-31"));
    }
    let leap_year = Period::Last3Months.resolve(date("2024-02-10"));
    assert_eq!(leap_year, range("2023-12-01", "2024-02-29"));
}

#[test]
fn the_year_to_date_ends_today() {
    let resolved = Period::YearToDate.resolve(date("2026-03-15"));
    assert_eq!(resolved, range("2026-01-01", "2026-03-15"));
}

#[test]
fn years_and_months_cover_their_own_length() {
    let today = date("2026-03-15");
    let year = Period::Year(2025).resolve(today);
    assert_eq!(year, range("2025-01-01", "2025-12-31"));
    let leap = Period::Month(month(2024, 2)).resolve(today);
    assert_eq!(leap, range("2024-02-01", "2024-02-29"));
    let common = Period::Month(month(2025, 2)).resolve(today);
    assert_eq!(common, range("2025-02-01", "2025-02-28"));
}

#[test]
fn a_custom_range_includes_its_ends_and_may_be_open() {
    let resolve = |from: Option<&str>, to: Option<&str>| {
        let period = Period::Custom {
            from: from.map(date),
            to: to.map(date),
        };
        period.resolve(date("2026-03-15"))
    };
    let closed = resolve(Some("2026-01-10"), Some("2026-02-20"));
    assert!(closed.contains(date("2026-01-10")) && closed.contains(date("2026-02-20")));
    assert!(!closed.contains(date("2026-01-09")) && !closed.contains(date("2026-02-21")));

    let open_start = resolve(None, Some("2026-02-20"));
    assert!(open_start.contains(date("1999-01-01")) && !open_start.contains(date("2026-02-21")));
    let open_end = resolve(Some("2026-01-10"), None);
    assert!(open_end.contains(date("2999-01-01")) && !open_end.contains(date("2026-01-09")));

    let reversed = resolve(Some("2026-03-01"), Some("2026-01-01"));
    assert_eq!(reversed, range("2026-01-01", "2026-03-01"));
}

#[test]
fn a_range_selects_the_transactions_inside() {
    let transactions = monthly(-100, "2025-12-31", 5, "Muster");
    let quarter = Period::Last3Months.resolve(date("2026-03-15"));
    let days: Vec<_> = quarter.select(&transactions).map(|row| row.date).collect();
    assert_eq!(days, ["2026-01-31", "2026-02-28", "2026-03-31"].map(date));
}

#[test]
fn months_and_years_are_offered_newest_first() {
    let transactions = ["2025-12-31", "2026-02-01", "2025-12-01", "2024-05-05"]
        .map(|day| transaction(-100, date(day), "Muster"));
    let months = [month(2026, 2), month(2025, 12), month(2024, 5)];
    assert_eq!(months_with_data(&transactions), months);
    assert_eq!(years_with_data(&transactions), [2026, 2025, 2024]);
    assert_eq!(
        Period::initial(&transactions),
        Period::Month(month(2026, 2))
    );
    assert_eq!(Period::initial(&[]), Period::AllTime);
}

// Donut

fn totals(amounts: &[i64]) -> Vec<CategoryTotal> {
    let total = |(index, &amount_cents): (usize, &i64)| CategoryTotal {
        category_id: Some(format!("cat-{index}")),
        amount_cents,
    };
    amounts.iter().enumerate().map(total).collect()
}

#[test]
fn few_categories_keep_their_own_slices() {
    for amounts in [&[500, 300, 100][..], &[8, 7, 6, 5, 4, 3, 2, 1]] {
        let slices = donut_slices(&totals(amounts), DONUT_SLICES);
        assert!(slices.iter().all(|slice| !slice.is_other()));
        let shown: Vec<i64> = slices.iter().map(|slice| slice.amount_cents).collect();
        assert_eq!(shown, amounts);
    }
}

#[test]
fn the_smallest_categories_are_merged() {
    let amounts = [1000, 900, 800, 700, 600, 500, 400, 300, 200, 100, 50];
    let slices = donut_slices(&totals(&amounts), DONUT_SLICES);
    assert_eq!(slices.len(), 8);
    let other = slices.last().unwrap();
    assert!(other.is_other());
    assert_eq!(other.category_ids.len(), 4);
    assert_eq!(other.amount_cents, 650);
    let sum: i64 = slices.iter().map(|slice| slice.amount_cents).sum();
    assert_eq!(sum, amounts.iter().sum::<i64>());
}

#[test]
fn uncategorized_spending_is_a_slice() {
    let transactions = [
        categorized(-500, "2026-01-01", "cat-a", Expense),
        transaction(-250, date("2026-01-02"), "Muster"),
    ];
    let slices = donut_slices(&spending_by_category(&transactions), DONUT_SLICES);
    let categories: Vec<_> = slices.into_iter().map(|slice| slice.category_ids).collect();
    assert_eq!(categories, [vec![Some("cat-a".to_owned())], vec![None]]);
}

#[test]
fn a_slice_lists_its_spending_biggest_first() {
    let transactions = [
        categorized(-1200, "2026-01-05", "cat-a", Expense),
        categorized(-4500, "2026-01-09", "cat-a", Expense),
        categorized(-300, "2026-01-11", "cat-b", Expense),
        categorized(900, "2026-01-12", "cat-a", Income),
        categorized(-700, "2026-01-13", "cat-a", Transfer),
        transaction(-400, date("2026-01-14"), "Muster"),
    ];
    let amounts = |category_ids: &[Option<String>]| -> Vec<i64> {
        let rows = spending_rows(&transactions, category_ids);
        rows.iter().map(|row| row.amount_cents).collect()
    };
    assert_eq!(amounts(&[Some("cat-a".to_owned())]), [-4500, -1200]);
    assert_eq!(amounts(&[Some("cat-b".to_owned()), None]), [-400, -300]);
}

// The series list (hand-calculated)

fn manual(id: &str, amount_cents: i64) -> ManualSeries {
    ManualSeries {
        id: id.to_owned(),
        label: "Verein".to_owned(),
        category_id: None,
        cadence: Cadence::Monthly,
        amount_cents,
        next_date: date("2026-10-31"),
    }
}

fn keys(series: &[RecurringSeries]) -> Vec<&str> {
    series
        .iter()
        .map(|series| series.merchant_key.as_str())
        .collect()
}

fn ended(key: &str, amount_cents: i64, last: &str) -> RecurringSeries {
    RecurringSeries {
        is_active: false,
        ..series(key, Cadence::Monthly, amount_cents, last, last)
    }
}

fn hide(key: &str) -> (String, SeriesOverride) {
    let change = SeriesOverride {
        label: None,
        is_hidden: true,
    };
    (key.to_owned(), change)
}

#[test]
fn detected_and_manual_series_are_merged() {
    let detected = [
        series("RENT", Cadence::Monthly, -90000, "2026-09-01", "2026-10-01"),
        series("GYM", Cadence::Monthly, -3000, "2026-09-01", "2026-10-01"),
        series("PHONE", Cadence::Monthly, -2000, "2026-09-01", "2026-10-01"),
        ended("OLD RENT", -80000, "2026-06-01"),
        ended("FORGOTTEN", -70000, "2025-06-01"),
    ];
    let overrides = BTreeMap::from([hide("GYM"), hide("FORGOTTEN")]);
    let added = [manual("one", 3000), manual("two", 2000)];
    let today = date("2026-09-20");

    let listed = listed_series(&detected, &overrides, &added, today);
    // Running ones first, then by size; on a tie the detected one leads.
    assert_eq!(
        keys(&listed),
        ["RENT", "manual:one", "PHONE", "manual:two", "OLD RENT"]
    );
    assert_eq!(listed[1].manual_id(), Some("one"));
    assert_eq!(listed[0].manual_id(), None);
    assert_eq!(listed[1].last_date, date("2026-09-30"));

    let hidden = hidden_series(&detected, &overrides, today);
    assert_eq!(keys(&hidden), ["GYM"]);
}

#[test]
fn an_override_renames_a_series() {
    let rent = series("RENT", Cadence::Monthly, -1, "2026-09-01", "2026-10-01");
    let rename = |label: Option<&str>| {
        let change = SeriesOverride {
            label: label.map(str::to_owned),
            is_hidden: false,
        };
        BTreeMap::from([("RENT".to_owned(), change)])
    };
    assert_eq!(display_label(&rent, &rename(Some("Flat"))), "Flat");
    assert_eq!(display_label(&rent, &rename(None)), "RENT");
    assert_eq!(display_label(&rent, &BTreeMap::new()), "RENT");
}

#[test]
fn candidates_are_the_merchants_without_a_running_series() {
    let mut transactions = monthly(-1000, "2026-01-01", 2, "Kiosk");
    transactions.push(Transaction {
        category_id: Some("cat-a".to_owned()),
        ..transaction(-2001, date("2026-02-01"), "KIOSK am Markt")
    });
    transactions.extend(monthly(-5000, "2026-01-01", 3, "Running"));
    transactions.extend(monthly(4000, "2025-01-01", 3, "Ended"));
    transactions.push(transaction(-99999, date("2026-01-01"), " "));
    let detected = [
        series(
            "RUNNING",
            Cadence::Monthly,
            -5000,
            "2026-03-01",
            "2026-04-01",
        ),
        ended("ENDED", 4000, "2025-03-01"),
    ];
    let candidates = manual_series_candidates(&transactions, &detected);
    let summary: Vec<_> = candidates
        .iter()
        .map(|candidate| (candidate.label.as_str(), candidate.amount_cents))
        .collect();
    // Of two transactions on the last day the later one names the merchant.
    assert_eq!(summary, [("Ended", 4000), ("KIOSK am Markt", -1000)]);
    assert_eq!(candidates[1].last_date, date("2026-02-01"));
    assert_eq!(candidates[1].category_id.as_deref(), Some("cat-a"));
    assert_eq!(candidates[1].transactions, 3);
}

// Expected income (hand-calculated)

#[test]
fn a_month_without_income_expects_the_last_salary() {
    let transactions = [
        categorized(300_000, "2026-01-28", SALARY_CATEGORY_ID, Income),
        categorized(310_000, "2026-02-27", SALARY_CATEGORY_ID, Income),
        categorized(5_000, "2026-02-28", SALARY_CATEGORY_ID, Income),
        categorized(-900, "2026-03-01", SALARY_CATEGORY_ID, Expense),
        categorized(7_000, "2026-03-05", "cat-income", Income),
        categorized(-20_000, "2026-04-02", "cat-a", Expense),
        categorized(400_000, "2026-05-28", SALARY_CATEGORY_ID, Income),
    ];
    let shown = |period: Period| {
        let range = period.resolve(date("2026-04-10"));
        let totals = income_expense(range.select(&transactions));
        let income = displayed_income(&transactions, &period, totals);
        (income.income_cents, income.net_cents, income.is_expected)
    };
    let april = Period::Month(month(2026, 4));
    assert_eq!(shown(april), (315_000, 295_000, true));
    // Any income of its own counts, and before the first salary there is nothing to expect.
    let march = Period::Month(month(2026, 3));
    assert_eq!(shown(march), (7_000, 6_100, false));
    let december = Period::Month(month(2025, 12));
    assert_eq!(shown(december), (0, 0, false));
    // The same days as April, but not selected as a month.
    let custom = Period::Custom {
        from: Some(date("2026-04-01")),
        to: Some(date("2026-04-30")),
    };
    assert_eq!(shown(custom), (0, -20_000, false));
}

// The balance projection (hand-calculated)

fn flows(net_cents: &[i64]) -> Vec<MonthlyFlow> {
    let flow = |(offset, &net): (i32, &i64)| MonthlyFlow {
        month: month(2026, 11).plus_months(offset),
        totals: IncomeExpense {
            income_cents: net.max(0),
            expense_cents: (-net).max(0),
        },
    };
    (0..).zip(net_cents).map(flow).collect()
}

const VARIABLE: VariableSpending = VariableSpending {
    mean_cents: 400,
    std_dev_cents: 100,
    sample_months: 12,
};

#[test]
fn the_balance_rolls_forward_within_a_widening_range() {
    let projection = project_balance(1_000, &flows(&[500, 0, 700, 400]), VARIABLE).unwrap();
    let point = |year, month_number, expected_cents, half_width| BalancePoint {
        month: month(year, month_number),
        expected_cents,
        low_cents: expected_cents - half_width,
        high_cents: expected_cents + half_width,
    };
    // 100 times the square roots of 1 to 4
    let expected = [
        point(2026, 11, 1_100, 100),
        point(2026, 12, 700, 141),
        point(2027, 1, 1_000, 173),
        point(2027, 2, 1_000, 200),
    ];
    assert_eq!(projection.points, expected);
    assert_eq!(projection.start_cents, 1_000);
    assert_eq!(projection.change_cents(), 0);
    assert!(!projection.may_fall_short());
}

#[test]
fn a_shortfall_is_reported_when_the_low_end_is_negative() {
    let falls_short = |net_worth| {
        let projection = project_balance(net_worth, &flows(&[400, 400]), VARIABLE).unwrap();
        projection.may_fall_short()
    };
    // The low end after two months is 141 below the net worth.
    assert!(falls_short(140));
    assert!(!falls_short(141));
    // Already negative today, although it recovers.
    let recovering = project_balance(-1, &flows(&[9_000]), VARIABLE).unwrap();
    assert!(recovering.may_fall_short());
}

#[test]
fn nothing_is_projected_without_fixed_items_and_history() {
    let no_history = VariableSpending::default();
    assert_eq!(project_balance(1_000, &flows(&[0, 0]), no_history), None);
    assert!(project_balance(1_000, &flows(&[0, 1]), no_history).is_some());
    assert!(project_balance(1_000, &flows(&[0, 0]), VARIABLE).is_some());
}

#[test]
fn the_forecast_starts_next_month() {
    assert_eq!(forecast_start(date("2026-12-31")), month(2027, 1));
    let added = RecurringSeries::from(&manual("one", -1500));
    let projected = forecast(&[added], forecast_start(date("2026-09-20")), 3);
    let months: Vec<_> = projected.iter().map(|flow| flow.month).collect();
    assert_eq!(months, [month(2026, 10), month(2026, 11), month(2026, 12)]);
    assert!(
        projected
            .iter()
            .all(|flow| flow.totals.expense_cents == 1500)
    );
}
