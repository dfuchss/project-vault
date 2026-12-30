//! The forecast on small, hand-calculated cases.

// The lint exception for tests does not cover their helper functions.
#![allow(clippy::unwrap_used)]

mod common;

use common::{date, monthly, months_after, series, transaction};
use vault_analytics::{
    Cadence, Forecast, IncomeExpense, MIN_OCCURRENCES, ManualSeries, RecurringSeries, Transaction,
    detect, forecast, monthly_fixed,
};
use vault_protocol::CategoryKind;

const EMPLOYER: &str = "Muster GmbH Lohn";
const RENT: &str = "Miete Musterwohnung";

/// The forecast with every detected series listed.
fn forecast_on(today: &str, transactions: &[Transaction]) -> Forecast {
    let detected = detect(transactions, MIN_OCCURRENCES, Some(date(today)));
    forecast(transactions, &detected, &detected, 0, date(today))
}

/// The irregular income and spending of a usual month.
fn irregular(forecast: &Forecast) -> (i64, i64) {
    let totals = forecast.irregular.unwrap().totals;
    (totals.income_cents, totals.expense_cents)
}

fn fixed_net(forecast: &Forecast) -> Vec<i64> {
    let months = forecast.months.iter();
    months.map(|month| month.fixed.net_cents()).collect()
}

fn months(forecast: &Forecast) -> Vec<String> {
    let months = forecast.months.iter();
    months.map(|month| month.month.to_string()).collect()
}

fn manual(label: &str, amount_cents: i64, next: &str) -> RecurringSeries {
    RecurringSeries::from(&ManualSeries {
        id: "own".to_owned(),
        label: label.to_owned(),
        category_id: None,
        cadence: Cadence::Monthly,
        amount_cents,
        next_date: date(next),
    })
}

/// One movement a month without a payer, so that no series explains it.
fn unexplained(start: &str, amounts: &[i64]) -> Vec<Transaction> {
    (0..)
        .zip(amounts)
        .map(|(month, &cents)| transaction(cents, months_after(start, month), ""))
        .collect()
}

// Where the projection starts and what is due

#[test]
fn a_salary_still_to_come_this_month_is_in_the_first_month() {
    // The July salary came on the 15th, and there is none in August yet.
    let mut transactions = monthly(300_000, "2026-02-15", 6, EMPLOYER);
    transactions.extend(monthly(-90_000, "2026-02-01", 7, RENT));
    transactions.push(transaction(-1_000, date("2026-08-16"), ""));
    let projected = forecast_on("2026-08-18", &transactions);
    assert_eq!(
        months(&projected),
        [
            "2026-08", "2026-09", "2026-10", "2026-11", "2026-12", "2027-01", "2027-02"
        ]
    );
    // The rent of August is already in the balance.
    let mut expected = vec![300_000];
    expected.extend([210_000; 6]);
    assert_eq!(fixed_net(&projected), expected);
}

#[test]
fn a_payment_overdue_since_last_month_is_expected_once() {
    let mut transactions = monthly(300_000, "2026-07-30", 5, EMPLOYER);
    transactions.push(transaction(-1_000, date("2027-01-04"), ""));
    let projected = forecast_on("2027-01-04", &transactions);
    // Those of 30 December and 30 January
    assert_eq!(fixed_net(&projected)[..2], [600_000, 300_000]);
}

#[test]
fn a_payment_already_booked_is_not_expected_again() {
    let transactions = monthly(300_000, "2026-07-28", 6, EMPLOYER);
    let projected = forecast_on("2026-12-30", &transactions);
    assert_eq!(fixed_net(&projected)[..2], [0, 300_000]);
}

#[test]
fn old_data_is_projected_through_the_months_since() {
    let mut transactions = monthly(-90_000, "2026-01-01", 5, RENT);
    transactions.push(transaction(-1_000, date("2026-05-20"), ""));
    let projected = forecast_on("2026-09-10", &transactions);
    let months = months(&projected);
    assert_eq!((months.len(), months[0].as_str()), (11, "2026-05"));
    assert_eq!(months[10], "2027-03");
    assert_eq!(fixed_net(&projected)[..2], [0, -90_000]);
    assert_eq!(fixed_net(&projected).iter().sum::<i64>(), -900_000);
}

#[test]
fn a_quarterly_series_is_projected_only_into_its_due_months() {
    let insurance = |last, next| [series("INS", Cadence::Quarterly, -34_500, last, next)];
    let flows = |last, next| {
        let listed = insurance(last, next);
        fixed_net(&forecast(&[], &[], &listed, 0, date("2026-07-31")))
    };
    assert_eq!(
        flows("2026-07-15", "2026-10-15"),
        [0, 0, 0, -34_500, 0, 0, -34_500]
    );
    // Due on 20 July and not booked yet
    assert_eq!(
        flows("2026-04-20", "2026-10-20"),
        [-34_500, 0, 0, -34_500, 0, 0, -34_500]
    );
}

#[test]
fn an_own_series_starts_on_the_date_of_the_user_or_after_its_last_payment() {
    let mut transactions = monthly(-1_500, "2026-09-03", 4, "Verein Muster");
    transactions.push(transaction(-1_000, date("2026-12-20"), ""));
    let first_months = |label, next| {
        let listed = [manual(label, -1_500, next)];
        let projected = forecast(&transactions, &[], &listed, 0, date("2026-12-20"));
        fixed_net(&projected)[..3].to_vec()
    };
    assert_eq!(
        first_months("Verein Muster", "2027-02-03"),
        [0, 0, -1_500],
        "the date lies ahead"
    );
    assert_eq!(
        first_months("Verein Muster", "2026-10-03"),
        [0, -1_500, -1_500],
        "it was paid on 3 December"
    );
    assert_eq!(
        first_months("Unseen", "2026-12-10"),
        [-1_500, -1_500, -1_500],
        "due on 10 December and not booked yet"
    );
    assert_eq!(
        first_months("Unseen", "2025-03-25"),
        [-1_500, -1_500, -1_500],
        "never ends, but misses nothing twice"
    );
}

// What is irregular

#[test]
fn irregular_income_and_refunds_count_as_well() {
    // January to June are full months; July only starts.
    let mut transactions = unexplained("2026-01-01", &[-40_000; 7]);
    transactions.extend(unexplained("2026-01-10", &[15_000; 6]));
    let projected = forecast_on("2026-07-01", &transactions);
    assert_eq!(irregular(&projected), (15_000, 40_000));
    assert_eq!(projected.months[1].irregular_net_cents, -25_000);
}

#[test]
fn only_full_months_are_averaged() {
    let mut transactions = unexplained("2026-02-01", &[-30_000; 5]);
    // The first and the last days of the account
    transactions.push(transaction(-500, date("2026-01-20"), ""));
    transactions.push(transaction(-700, date("2026-07-10"), ""));
    let card = |cents, day| Transaction {
        account_id: "card".to_owned(),
        ..transaction(cents, date(day), "")
    };
    // The card goes back further than the account.
    transactions.push(card(-900, "2025-11-15"));
    transactions.push(card(-900, "2025-12-15"));
    let projected = forecast_on("2026-07-10", &transactions);
    assert_eq!(irregular(&projected), (0, 30_000));
    assert_eq!(projected.irregular.unwrap().sample_months, 5);
    // 21 of the 31 days of July are left.
    assert_eq!(projected.months[0].irregular_net_cents, -20_323);
    assert_eq!(projected.months[1].irregular_net_cents, -30_000);
}

#[test]
fn a_full_month_without_movements_counts_as_zero() {
    let mut transactions = unexplained("2026-01-01", &[-30_000, 0, -30_000]);
    transactions.remove(1);
    transactions.push(transaction(0, date("2026-04-01"), ""));
    let projected = forecast_on("2026-04-01", &transactions);
    assert_eq!(projected.irregular.unwrap().sample_months, 3);
    let (_, spending) = irregular(&projected);
    // The weights are 1 for March, 0.8909 for February and 0.7937 for January.
    assert_eq!(spending, 20_044);
}

#[test]
fn a_hidden_series_is_irregular_but_an_ended_one_is_not() {
    let mut transactions = monthly(-5_000, "2026-01-05", 7, "Fitnessstudio Muster");
    transactions.extend(monthly(-1_300, "2026-01-08", 3, "Streamingdienst Muster"));
    transactions.push(transaction(0, date("2026-01-01"), ""));
    let today = date("2026-07-31");
    let detected = detect(&transactions, MIN_OCCURRENCES, Some(today));
    assert_eq!(detected.len(), 2);
    let listed_and_hidden = forecast(&transactions, &detected, &detected[1..], 0, today);
    assert_eq!(irregular(&listed_and_hidden), (0, 5_000));
    assert_eq!(fixed_net(&listed_and_hidden), [0; 7]);
    let listed = forecast(&transactions, &detected, &detected, 0, today);
    assert_eq!(irregular(&listed), (0, 0));
    assert_eq!(fixed_net(&listed)[1], -5_000);
}

#[test]
fn an_own_series_is_not_irregular_too() {
    // Another purchase there does not belong to the series.
    let mut transactions = monthly(-5_000, "2026-01-01", 7, "Verein Muster");
    transactions.extend(monthly(-9_000, "2026-01-20", 6, "VEREIN Shop"));
    let listed = [manual("Verein Muster", -5_000, "2026-08-01")];
    let projected = forecast(&transactions, &[], &listed, 0, date("2026-07-01"));
    assert_eq!(irregular(&projected), (0, 9_000));
    let without = forecast(&transactions, &[], &[], 0, date("2026-07-01"));
    assert_eq!(irregular(&without), (0, 14_000));
}

#[test]
fn an_earlier_price_level_is_fixed() {
    let mut transactions = monthly(-85_000, "2026-01-01", 6, RENT);
    transactions.extend(monthly(-100_000, "2026-07-01", 3, RENT));
    transactions.extend(unexplained("2026-01-04", &[-20_000; 9]));
    let projected = forecast_on("2026-09-20", &transactions);
    assert_eq!(irregular(&projected), (0, 20_000));
    assert_eq!(fixed_net(&projected)[1], -100_000);
}

#[test]
fn transfers_count_nowhere() {
    let mut transactions = unexplained("2026-01-01", &[-10_000; 5]);
    transactions.push(Transaction {
        kind: Some(CategoryKind::Transfer),
        ..transaction(-500_000, date("2026-03-10"), "Umbuchung Sparen")
    });
    assert_eq!(
        irregular(&forecast_on("2026-05-01", &transactions)),
        (0, 10_000)
    );
}

#[test]
fn of_a_salary_with_a_bonus_only_the_bonus_is_irregular() {
    let mut transactions = monthly(300_000, "2026-01-28", 6, EMPLOYER);
    transactions.push(transaction(-100, date("2026-01-01"), ""));
    let bonus_income = |transactions: &[Transaction]| {
        let projected = forecast_on("2026-06-30", transactions);
        assert_eq!(projected.irregular.unwrap().sample_months, 5);
        // The June salary is booked, so July is next.
        assert_eq!(fixed_net(&projected)[..2], [0, 300_000]);
        irregular(&projected).0
    };
    assert_eq!(bonus_income(&transactions), 0);
    // Weights: May 1, April 0.8909, March 0.7937, February 0.7071, January 0.63; March has a share
    // of 0.1973.
    let mut on_top = transactions.clone();
    on_top[2].amount_cents = 450_000;
    assert_eq!(bonus_income(&on_top), 29_603);
    // Besides the salary, the whole payment is a bonus.
    let mut besides = transactions;
    besides.push(transaction(450_000, date("2026-03-15"), EMPLOYER));
    assert_eq!(bonus_income(&besides), 88_810);
}

// The estimate and its range

#[test]
fn recent_months_weigh_more() {
    let mut transactions = unexplained("2026-01-01", &[-10_000, 0, 0, 0, 0, 0]);
    transactions.push(transaction(-10_000, date("2026-07-01"), ""));
    transactions.push(transaction(0, date("2026-07-31"), ""));
    let projected = forecast_on("2026-07-31", &transactions);
    // January is six months older than July and weighs half as much; all seven weights add up to 5.083.
    assert_eq!(irregular(&projected), (0, 2_951));
}

#[test]
fn an_extreme_month_is_limited_in_the_mean_but_not_in_the_range() {
    let usual = [-10_000, -11_000, -12_000, -13_000, -14_000];
    let mut transactions = unexplained("2026-01-01", &usual);
    transactions.push(transaction(0, date("2026-06-01"), ""));
    let calm = forecast_on("2026-06-01", &transactions);
    assert_eq!(irregular(&calm), (0, 12_230));
    // The median stays 12000 with a deviation of 1000, so at most 12000 + 3 * 1.4826 * 1000 count.
    transactions[4].amount_cents = -500_000;
    let extreme = forecast_on("2026-06-01", &transactions);
    assert_eq!(irregular(&extreme), (0, 12_838));
    let std_dev = |forecast: &Forecast| forecast.irregular.unwrap().spread.unwrap().std_dev_cents;
    assert!(std_dev(&calm) < 2_000);
    assert!(std_dev(&extreme) > 200_000);
    // An extreme income is limited the same way: the median is -11000 now, so at least 6552 is spent.
    transactions[4].amount_cents = 500_000;
    let windfall = forecast_on("2026-06-01", &transactions);
    assert_eq!(irregular(&windfall), (0, 10_378));
}

#[test]
fn the_range_covers_the_months_and_the_uncertainty_of_the_mean() {
    let mut transactions = unexplained("2026-01-01", &[-10_000, -20_000, -30_000]);
    transactions.push(transaction(0, date("2026-04-30"), ""));
    let projected = forecast_on("2026-04-30", &transactions);
    let spread = projected.irregular.unwrap().spread.unwrap();
    // Four months, April with zero; weights 1, 0.8909, 0.7937, 0.7071
    assert_eq!(projected.irregular.unwrap().sample_months, 4);
    assert!((spread.effective_months - 3.935).abs() < 0.001);
    assert_eq!(spread.std_dev_cents, 13_522);
    let half_widths: Vec<i64> = projected
        .months
        .iter()
        .map(|month| month.high_cents - month.expected_cents)
        .collect();
    // Nothing is left of April. After k months: 1.638 * 13522 * sqrt(k + k * k / 3.935)
    assert_eq!(half_widths[..4], [0, 24_804, 38_469, 50_930]);
    for month in &projected.months {
        assert_eq!(
            month.high_cents - month.expected_cents,
            month.expected_cents - month.low_cents
        );
    }
}

#[test]
fn two_months_are_too_few_for_a_range() {
    let mut transactions = unexplained("2026-01-01", &[-10_000, -20_000]);
    transactions.push(transaction(0, date("2026-03-15"), ""));
    let projected = forecast_on("2026-03-15", &transactions);
    let irregular = projected.irregular.unwrap();
    assert_eq!((irregular.sample_months, irregular.spread), (2, None));
    for month in &projected.months {
        assert_eq!(month.low_cents, month.expected_cents);
        assert_eq!(month.high_cents, month.expected_cents);
    }
}

#[test]
fn without_a_full_month_only_series_are_projected() {
    let transactions = [transaction(-5_000, date("2026-03-10"), "")];
    let today = date("2026-03-15");
    let nothing = forecast(&transactions, &[], &[], 1_000, today);
    assert_eq!((nothing.irregular, nothing.months.len()), (None, 0));
    assert_eq!(nothing.change_cents(), 0);
    let listed = [manual("Verein Muster", -1_500, "2026-04-01")];
    let projected = forecast(&transactions, &[], &listed, 1_000, today);
    assert_eq!(projected.irregular, None);
    assert_eq!(fixed_net(&projected)[..2], [0, -1_500]);
}

// The balance

#[test]
fn the_balance_adds_up_month_by_month() {
    let mut transactions = monthly(300_000, "2026-01-28", 6, EMPLOYER);
    transactions.extend(monthly(-90_000, "2026-01-01", 7, RENT));
    transactions.extend(unexplained("2026-01-10", &[-50_000; 6]));
    let today = date("2026-07-20");
    let detected = detect(&transactions, MIN_OCCURRENCES, Some(today));
    let projected = forecast(&transactions, &detected, &detected, 100_000, today);
    let mut balance = 100_000;
    for month in &projected.months {
        balance += month.fixed.net_cents() + month.irregular_net_cents;
        assert_eq!(month.expected_cents, balance);
    }
    // The data ends on 1 July: 30 of 31 days are left.
    assert_eq!(projected.months[0].expected_cents, 351_613);
    assert_eq!(projected.change_cents(), 251_613 + 6 * 160_000);
    assert!(!projected.may_fall_short());
}

#[test]
fn a_shortfall_is_reported_when_the_low_end_is_negative() {
    let transactions = unexplained("2026-01-01", &[-10_000, 10_000, -10_000, 10_000, 0]);
    let today = date("2026-05-01");
    let falls_short =
        |net_worth| forecast(&transactions, &[], &[], net_worth, today).may_fall_short();
    let lowest = forecast(&transactions, &[], &[], 0, today);
    let lowest = lowest.months.iter().map(|month| month.low_cents).min();
    let enough = -lowest.unwrap();
    assert!(enough > 0);
    assert!(!falls_short(enough));
    assert!(falls_short(enough - 1));
    // Already negative today, although it recovers.
    let salary = [series(
        "SALARY",
        Cadence::Monthly,
        9_000,
        "2026-04-20",
        "2026-05-20",
    )];
    assert!(forecast(&[], &[], &salary, -1, today).may_fall_short());
}

#[test]
fn rarer_series_count_with_their_share_of_a_month() {
    let listed = [
        series("PAY", Cadence::Monthly, 300_000, "2026-04-30", "2026-05-30"),
        series(
            "RENT",
            Cadence::Monthly,
            -90_000,
            "2026-04-01",
            "2026-05-01",
        ),
        series(
            "POWER",
            Cadence::Quarterly,
            -30_000,
            "2026-04-01",
            "2026-07-01",
        ),
        series("CAR", Cadence::Yearly, -60_000, "2026-04-01", "2027-04-01"),
        RecurringSeries {
            is_active: false,
            ..series("OLD", Cadence::Monthly, -7_000, "2026-01-01", "2026-02-01")
        },
    ];
    let expected = IncomeExpense {
        income_cents: 300_000,
        expense_cents: 90_000 + 10_000 + 5_000,
    };
    assert_eq!(monthly_fixed(&listed), expected);
}
