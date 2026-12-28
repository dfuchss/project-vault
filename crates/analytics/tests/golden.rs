//! Compares the analysis with fixed reference results (`fixtures/golden/analytics.json`), exported
//! once from app version 0.5.

// The lint exception for tests does not cover their helper functions.
#![allow(clippy::unwrap_used)]

mod common;

use std::collections::HashMap;

use common::{array, date, golden_cases, golden_transactions, optional_date, text};
use serde_json::{Value, json};
use vault_analytics::{
    IncomeExpense, MonthlyFlow, RecurringSeries, Transaction, detect, forecast, income_expense,
    merchant_key, monthly_cashflow, monthly_fixed, spending_by_category, variable_monthly_spending,
};

const FILE: &str = "analytics.json";

#[test]
fn merchant_keys() {
    for case in golden_cases(FILE, "merchantKeys") {
        assert_eq!(merchant_key(text(&case["text"])), case["key"], "{case}");
    }
}

/// The key of every Unicode character, so upper-casing and trimming are equal for all input.
#[test]
fn character_keys() {
    let cases = golden_cases(FILE, "characterKeys");
    let changed: HashMap<&str, &str> = cases
        .iter()
        .flat_map(|case| case.as_object().unwrap())
        .map(|(character, key)| (character.as_str(), text(key)))
        .collect();
    let differences: Vec<char> = ('\0'..=char::MAX)
        .filter(|character| {
            let character = character.to_string();
            let expected = changed.get(character.as_str()).copied();
            merchant_key(&character) != expected.unwrap_or(&character)
        })
        .collect();
    assert_eq!(differences, []);
}

#[test]
fn totals() {
    for case in golden_cases(FILE, "dataSets") {
        let transactions = golden_transactions(&case["transactions"]);
        let by_category: Vec<Value> = spending_by_category(&transactions)
            .iter()
            .map(
                |total| json!({"categoryId": total.category_id, "amountCents": total.amount_cents}),
            )
            .collect();
        assert_eq!(
            income_expense_json(income_expense(&transactions)),
            case["incomeExpense"]
        );
        assert_eq!(json!(by_category), case["spendingByCategory"]);
        assert_eq!(
            flows_json(&monthly_cashflow(&transactions)),
            case["monthlyCashflow"]
        );
    }
}

#[test]
fn detections_and_forecasts() {
    for (index, case) in golden_cases(FILE, "dataSets").iter().enumerate() {
        let transactions = golden_transactions(&case["transactions"]);
        for expected in array(&case["detections"]) {
            assert_eq!(
                &detection_json(&transactions, expected),
                expected,
                "data set {index}"
            );
        }
    }
}

/// Repeats the detection with the parameters of `expected`.
fn detection_json(transactions: &[Transaction], expected: &Value) -> Value {
    let min_occurrences = usize::try_from(expected["minOccurrences"].as_u64().unwrap()).unwrap();
    let series = detect(
        transactions,
        min_occurrences,
        optional_date(&expected["asOf"]),
    );
    let spending = |case: &Value| {
        let window = usize::try_from(case["windowMonths"].as_u64().unwrap()).unwrap();
        let spending = variable_monthly_spending(transactions, &series, window);
        json!({
            "windowMonths": window,
            "meanCents": spending.mean_cents,
            "stdDevCents": spending.std_dev_cents,
            "sampleMonths": spending.sample_months,
        })
    };
    let projection = |case: &Value| {
        let months = u16::try_from(case["months"].as_u64().unwrap()).unwrap();
        let start = date(text(&case["from"])).into();
        let flows = forecast(&series, start, months);
        json!({"from": case["from"], "months": months, "flows": flows_json(&flows)})
    };
    let variable_spending = array(&expected["variableSpending"]).iter().map(spending);
    let forecasts = array(&expected["forecasts"]).iter().map(projection);
    json!({
        "asOf": expected["asOf"],
        "minOccurrences": min_occurrences,
        "series": series.iter().map(series_json).collect::<Vec<_>>(),
        "monthlyFixed": income_expense_json(monthly_fixed(&series)),
        "variableSpending": variable_spending.collect::<Vec<_>>(),
        "forecasts": forecasts.collect::<Vec<_>>(),
    })
}

fn series_json(series: &RecurringSeries) -> Value {
    json!({
        "merchantKey": series.merchant_key,
        "label": series.label,
        "categoryId": series.category_id,
        "cadence": series.cadence.name(),
        "typicalAmountCents": series.typical_amount_cents,
        "lastDate": series.last_date.to_string(),
        "nextExpectedDate": series.next_expected_date.to_string(),
        "occurrences": series.occurrences,
        "isActive": series.is_active,
        "amountChange": series.amount_change.map(|change| json!({
            "previousCents": change.previous_cents,
            "currentCents": change.current_cents,
            "since": change.since.to_string(),
        })),
        "levelsCents": series.levels_cents,
        "forgettableAfter": series.forgettable_after().to_string(),
    })
}

fn flows_json(flows: &[MonthlyFlow]) -> Value {
    let flow = |flow: &MonthlyFlow| {
        json!([
            flow.month.to_string(),
            flow.totals.income_cents,
            flow.totals.expense_cents
        ])
    };
    flows.iter().map(flow).collect()
}

fn income_expense_json(totals: IncomeExpense) -> Value {
    json!({"incomeCents": totals.income_cents, "expenseCents": totals.expense_cents})
}
