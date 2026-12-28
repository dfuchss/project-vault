//! Detection of recurring series and what is derived from them (the Kotlin `RecurringTest`).

mod common;

use common::{date, monthly, months_after, series, transaction};
use jiff::ToSpan;
use vault_analytics::{
    AmountChange, Cadence, MIN_OCCURRENCES, RecurringSeries, Transaction, VARIABLE_SPENDING_MONTHS,
    detect, forecast, income_expense, monthly_fixed, variable_monthly_spending,
};
use vault_protocol::CategoryKind;

const GROCER: &str = "REWE.Markt/DE";
const RENT: &str = "Miete Musterwohnung";

fn detect_as_of(transactions: &[Transaction], as_of: &str) -> Vec<RecurringSeries> {
    detect(transactions, MIN_OCCURRENCES, Some(date(as_of)))
}

fn detect_all(transactions: &[Transaction]) -> Vec<RecurringSeries> {
    detect(transactions, MIN_OCCURRENCES, None)
}

fn only(mut series: Vec<RecurringSeries>) -> RecurringSeries {
    assert_eq!(series.len(), 1, "{series:?}");
    series.remove(0)
}

fn with_kind(transactions: Vec<Transaction>, kind: CategoryKind) -> Vec<Transaction> {
    let with_kind = |transaction| Transaction {
        kind: Some(kind),
        ..transaction
    };
    transactions.into_iter().map(with_kind).collect()
}

#[test]
fn a_subscription_is_detected_but_not_frequent_groceries() {
    let mut transactions = monthly(-1099, "2026-05-08", 3, "Spotify/Stockholm/../SE");
    for (cents, day) in [(-2340, 2), (-3910, 9), (-2150, 16), (-2880, 23)] {
        transactions.push(transaction(cents, jiff::civil::date(2026, 7, day), GROCER));
    }
    let spotify = only(detect_all(&transactions));
    assert_eq!(spotify.merchant_key, "SPOTIFY");
    assert_eq!(spotify.cadence, Cadence::Monthly);
    assert_eq!(spotify.typical_amount_cents, -1099);
    assert_eq!(spotify.next_expected_date, date("2026-08-08"));
}

#[test]
fn variable_spending_excludes_fixed_bills() {
    let mut transactions = monthly(-85_000, "2026-05-01", 3, RENT);
    transactions.extend(with_kind(
        monthly(342_500, "2026-05-28", 3, "Muster GmbH Lohn"),
        CategoryKind::Income,
    ));
    transactions.extend(with_kind(
        monthly(-53_000, "2026-07-15", 1, "Umbuchung Sparen"),
        CategoryKind::Transfer,
    ));
    transactions.push(transaction(-12_000, date("2026-05-10"), GROCER));
    transactions.push(transaction(-24_000, date("2026-06-12"), "EDEKA/DE"));
    transactions.push(transaction(
        -36_000,
        date("2026-07-14"),
        "Restaurant Muster",
    ));

    let detected = detect_all(&transactions);
    let variable = variable_monthly_spending(&transactions, &detected, VARIABLE_SPENDING_MONTHS);
    assert_eq!(variable.sample_months, 3);
    assert_eq!(variable.mean_cents, 24_000);
    // sqrt(9600) = 97.98 euros
    assert_eq!(variable.std_dev_cents, 9_798);
}

#[test]
fn transfers_are_never_recurring() {
    let mut transactions = monthly(-47500, "2026-05-01", 3, "Kreditkartenabrechnung Visa");
    transactions.extend(monthly(-23400, "2026-05-05", 3, "Sparen Tagesgeld"));
    let mut transactions = with_kind(transactions, CategoryKind::Transfer);
    transactions.extend(monthly(328_000, "2026-05-28", 3, "Muster GmbH Lohn/Gehalt"));
    assert_eq!(only(detect_all(&transactions)).merchant_key, "MUSTER");
}

#[test]
fn a_salary_is_separated_from_the_varied_payments_of_the_employer() {
    let mut transactions = monthly(328_000, "2026-01-28", 7, "Muster GmbH Lohn/Gehalt");
    transactions.push(transaction(
        18750,
        date("2026-07-09"),
        "Muster GmbH Reisekosten",
    ));
    transactions.push(transaction(
        224_900,
        date("2026-07-10"),
        "Muster GmbH Vorschuss",
    ));
    transactions.push(transaction(61200, date("2026-06-15"), "Muster GmbH Bonus"));
    let salary = only(detect_all(&transactions));
    assert_eq!(salary.typical_amount_cents, 328_000);
    assert_eq!(salary.cadence, Cadence::Monthly);
}

#[test]
fn irregular_gaps_with_a_monthly_median_are_rejected() {
    let transactions = ["2026-05-01", "2026-05-11", "2026-06-30"]
        .map(|day| transaction(-1450, date(day), "PayPal Sammelkonto"));
    assert_eq!(detect_all(&transactions), []);
}

#[test]
fn a_single_skipped_month_is_tolerated() {
    let transactions = ["2026-05-05", "2026-06-05", "2026-08-05", "2026-09-05"]
        .map(|day| transaction(-1290, date(day), "Netflix"));
    assert_eq!(only(detect_all(&transactions)).cadence, Cadence::Monthly);
}

#[test]
fn a_changed_amount_reports_the_current_level() {
    let mut transactions = monthly(-85_000, "2026-01-01", 6, RENT);
    transactions.extend(monthly(-91_000, "2026-07-01", 3, RENT));
    let rent = only(detect_as_of(&transactions, "2026-09-20"));
    assert_eq!(rent.typical_amount_cents, -91_000);
    assert_eq!(rent.occurrences, 9);
    let change = AmountChange {
        previous_cents: -85_000,
        current_cents: -91_000,
        since: date("2026-07-01"),
    };
    assert_eq!(rent.amount_change, Some(change));
    assert_eq!(rent.levels_cents, [-91_000, -85_000]);
}

#[test]
fn a_jump_beyond_the_cluster_tolerance_stays_one_series() {
    let mut transactions = monthly(-85_000, "2026-01-01", 6, RENT);
    transactions.extend(monthly(-100_000, "2026-07-01", 3, RENT));
    let rent = only(detect_as_of(&transactions, "2026-09-20"));
    assert_eq!(rent.typical_amount_cents, -100_000);
    assert_eq!(rent.amount_change.unwrap().previous_cents, -85_000);
}

#[test]
fn concurrent_series_of_one_payer_stay_separate() {
    let mut transactions = monthly(-85_000, "2026-01-01", 8, "Musterverwaltung GmbH");
    transactions.extend(monthly(-12_000, "2026-01-01", 8, "Musterverwaltung GmbH"));
    let detected = detect_as_of(&transactions, "2026-08-20");
    assert_eq!(detected.len(), 2);
    assert!(detected.iter().all(|series| series.amount_change.is_none()));
}

#[test]
fn a_single_outlier_is_not_a_price_change() {
    let mut transactions = monthly(-4999, "2026-01-08", 5, "Fitnessstudio Muster");
    transactions[2].amount_cents = -14_900;
    let gym = only(detect_as_of(&transactions, "2026-05-20"));
    assert_eq!(gym.typical_amount_cents, -4999);
    assert_eq!(gym.amount_change, None);
}

#[test]
fn a_series_that_stops_leaves_the_forecast() {
    let mut transactions = monthly(-1299, "2026-01-08", 4, "Streamingdienst Muster");
    // Weekly groceries at seven different sums keep the data going without a cadence.
    transactions.extend((0..36_i32).map(|week| {
        let cents = -2000 - i64::from(week % 7) * 1300;
        transaction(cents, date("2026-01-05") + (week * 7).days(), GROCER)
    }));
    let detected = detect_as_of(&transactions, "2026-09-20");
    let subscription = detected
        .iter()
        .find(|series| series.merchant_key == "STREAMINGDIENST")
        .unwrap();
    assert!(!subscription.is_active);
    assert_eq!(subscription.last_date, date("2026-04-08"));
    let flows = forecast(&detected, date("2026-10-01").into(), 6);
    assert!(flows.iter().all(|flow| flow.totals.expense_cents == 0));
    assert_eq!(monthly_fixed(&detected).expense_cents, 0);
}

#[test]
fn a_series_within_its_grace_period_stays_active() {
    let mut transactions = monthly(-699, "2026-01-03", 7, "Cloudspeicher Muster");
    transactions.push(transaction(-3450, date("2026-08-18"), GROCER));
    assert!(only(detect_as_of(&transactions, "2026-08-18")).is_active);
}

#[test]
fn a_resumed_series_is_active_again() {
    let mut transactions = monthly(-2500, "2026-01-05", 3, "Zeitschrift Muster");
    transactions.extend(monthly(-2500, "2026-07-05", 3, "Zeitschrift Muster"));
    let magazine = only(detect_as_of(&transactions, "2026-09-20"));
    assert!(magazine.is_active);
    assert_eq!(magazine.occurrences, 6);
    assert_eq!(magazine.next_expected_date, date("2026-10-05"));
}

#[test]
fn a_yearly_series_is_not_stale_after_eleven_months() {
    let detect_on = |day: &str| {
        let mut transactions: Vec<_> = (0..3)
            .map(|year| {
                transaction(
                    -28_900,
                    months_after("2024-03-01", year * 12),
                    "Versicherung",
                )
            })
            .collect();
        transactions.push(transaction(-3450, date(day), GROCER));
        only(detect_as_of(&transactions, day))
    };
    let not_due = detect_on("2027-02-01");
    assert_eq!(not_due.cadence, Cadence::Yearly);
    assert!(not_due.is_active);
    assert_eq!(not_due.next_expected_date, date("2027-03-01"));
    assert!(!detect_on("2027-04-05").is_active);
}

#[test]
fn an_ended_series_is_kept_longer_the_rarer_it_was() {
    let days = [
        (Cadence::Monthly, 180),
        (Cadence::Quarterly, 224),
        (Cadence::Yearly, 772),
    ];
    for (cadence, days) in days {
        let ended = series("X", cadence, -1000, "2026-03-01", "2026-03-01");
        assert_eq!(ended.forgettable_after(), date("2026-03-01") + days.days());
    }
}

#[test]
fn staleness_is_measured_against_the_data() {
    let transactions = monthly(-1299, "2026-01-08", 5, "Streamingdienst Muster");
    assert!(only(detect_as_of(&transactions, "2026-12-01")).is_active);
}

#[test]
fn missed_month_end_dates_are_advanced_month_by_month() {
    let mut transactions = ["2025-11-30", "2025-12-31", "2026-01-31"]
        .map(|day| transaction(-85_000, date(day), RENT))
        .to_vec();
    transactions.push(transaction(-3450, date("2026-03-20"), GROCER));
    let rent = only(detect_all(&transactions));
    assert!(rent.is_active);
    // 31 January, 28 February, 28 March
    assert_eq!(rent.next_expected_date, date("2026-03-28"));
}

#[test]
fn a_quarterly_series_is_projected_only_into_its_due_months() {
    let insurance = series(
        "INS",
        Cadence::Quarterly,
        -34500,
        "2026-07-15",
        "2026-10-15",
    );
    let flows = forecast(&[insurance], date("2026-08-01").into(), 6);
    let expenses: Vec<i64> = flows.iter().map(|flow| flow.totals.expense_cents).collect();
    assert_eq!(expenses, [0, 0, 34500, 0, 0, 34500]);
}

#[test]
fn a_past_date_is_advanced_into_the_forecast() {
    let start = date("2026-08-01").into();
    let expenses = |cadence| -> Vec<i64> {
        let rent = series("X", cadence, -47500, "2026-05-10", "2026-06-10");
        let flows = forecast(&[rent], start, 3);
        flows.iter().map(|flow| flow.totals.expense_cents).collect()
    };
    assert_eq!(expenses(Cadence::Monthly), [47500; 3]);
    // June is over, so September is next.
    assert_eq!(expenses(Cadence::Quarterly), [0, 47500, 0]);
}

#[test]
fn income_and_expense_are_projected() {
    let both = [
        series(
            "MUSTER",
            Cadence::Monthly,
            342_500,
            "2026-07-30",
            "2026-08-30",
        ),
        series(
            "MIETE",
            Cadence::Monthly,
            -85_000,
            "2026-07-01",
            "2026-08-01",
        ),
    ];
    let flows = forecast(&both, date("2026-08-01").into(), 3);
    assert_eq!(flows.len(), 3);
    for flow in flows {
        assert_eq!(flow.totals, monthly_fixed(&both));
        assert_eq!(flow.totals.income_cents, 342_500);
        assert_eq!(flow.totals.expense_cents, 85_000);
        assert_eq!(flow.totals.net_cents(), 257_500);
    }
}

#[test]
fn payments_at_an_old_price_level_count_as_fixed() {
    let mut transactions = monthly(-85_000, "2026-01-01", 6, RENT);
    transactions.extend(monthly(-100_000, "2026-07-01", 3, RENT));
    // Two irregular trips a month form no cadence.
    transactions.extend(monthly(-10_000, "2026-01-04", 9, GROCER));
    transactions.extend(monthly(-10_000, "2026-01-19", 9, GROCER));
    let detected = detect_as_of(&transactions, "2026-09-20");
    let variable = variable_monthly_spending(&transactions, &detected, VARIABLE_SPENDING_MONTHS);
    assert_eq!(variable.sample_months, 9);
    assert_eq!(variable.mean_cents, 20_000);
    assert_eq!(variable.std_dev_cents, 0);
}

#[test]
fn an_empty_history_has_no_series() {
    assert_eq!(detect_as_of(&[], "2026-01-01"), []);
    assert_eq!(income_expense(&[]).net_cents(), 0);
    let variable = variable_monthly_spending(&[], &[], VARIABLE_SPENDING_MONTHS);
    assert_eq!(variable.sample_months, 0);
}
