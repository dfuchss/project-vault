//! Compares the dashboard logic with fixed reference results (`fixtures/golden/dashboard.json`),
//! exported once from app version 0.5.

// The lint exception for tests does not cover their helper functions.
#![allow(clippy::unwrap_used)]

mod common;

use std::collections::BTreeMap;

use common::{
    array, date, golden_cases, golden_transactions, optional_date, optional_text, series, text,
};
use serde_json::{Value, json};
use vault_analytics::{
    Cadence, CategoryTotal, ManualSeries, Period, RecurringSeries, donut_slices, listed_series,
    manual_series_candidates, spending_rows,
};

const FILE: &str = "dashboard.json";

fn golden_period(case: &Value) -> Period {
    match text(&case["kind"]) {
        "ALL_TIME" => Period::AllTime,
        "LAST_3M" => Period::Last3Months,
        "LAST_6M" => Period::Last6Months,
        "LAST_12M" => Period::Last12Months,
        "YEAR_TO_DATE" => Period::YearToDate,
        "YEAR" => Period::Year(i16::try_from(case["year"].as_i64().unwrap()).unwrap()),
        "MONTH" => Period::Month(date(text(&case["month"])).into()),
        "CUSTOM" => Period::Custom {
            from: optional_date(&case["customFrom"]),
            to: optional_date(&case["customTo"]),
        },
        other => panic!("unknown period {other}"),
    }
}

#[test]
fn periods() {
    let transactions = golden_transactions(&golden_cases(FILE, "spendingRows")[0]["transactions"]);
    for case in golden_cases(FILE, "periods") {
        let range = golden_period(&case).resolve(date(text(&case["today"])));
        assert_eq!(range.from, optional_date(&case["from"]), "{case}");
        assert_eq!(range.to, optional_date(&case["to"]), "{case}");
        let expected: Vec<_> = array(&case["selected"])
            .iter()
            .map(|index| &transactions[usize::try_from(index.as_u64().unwrap()).unwrap()])
            .collect();
        assert_eq!(range.select(&transactions).collect::<Vec<_>>(), expected);
    }
}

#[test]
fn donuts() {
    for case in golden_cases(FILE, "donuts") {
        let totals: Vec<CategoryTotal> = array(&case["totals"])
            .iter()
            .map(|total| CategoryTotal {
                category_id: optional_text(&total["categoryId"]),
                amount_cents: total["amountCents"].as_i64().unwrap(),
            })
            .collect();
        let max_slices = usize::try_from(case["maxSlices"].as_u64().unwrap()).unwrap();
        let slices: Vec<Value> = donut_slices(&totals, max_slices)
            .iter()
            .map(|slice| {
                json!({
                    "categoryIds": slice.category_ids,
                    "amountCents": slice.amount_cents,
                    "isOther": slice.is_other(),
                })
            })
            .collect();
        assert_eq!(json!(slices), case["slices"]);
    }
}

#[test]
fn rows_behind_a_slice() {
    for case in golden_cases(FILE, "spendingRows") {
        let transactions = golden_transactions(&case["transactions"]);
        let category_ids: Vec<_> = array(&case["categoryIds"])
            .iter()
            .map(optional_text)
            .collect();
        let expected = golden_transactions(&case["rows"]);
        assert_eq!(
            spending_rows(&transactions, &category_ids),
            expected.iter().collect::<Vec<_>>()
        );
    }
}

#[test]
fn ended_series_leave_the_list() {
    for case in golden_cases(FILE, "worthListing") {
        let last = text(&case["lastDate"]);
        let cadence = Cadence::from_stored(text(&case["cadence"]));
        let detected = RecurringSeries {
            is_active: case["isActive"].as_bool().unwrap(),
            ..series("X", cadence, -1000, last, last)
        };
        let today = date(text(&case["today"]));
        let listed = listed_series(&[detected], &BTreeMap::new(), &[], today);
        assert_eq!(!listed.is_empty(), case["worthListing"], "{case}");
    }
}

#[test]
fn candidate_amounts_are_medians() {
    for case in golden_cases(FILE, "medians") {
        let transactions: Vec<_> = array(&case["values"])
            .iter()
            .map(|cents| common::transaction(cents.as_i64().unwrap(), date("2026-01-01"), "Muster"))
            .collect();
        let candidates = manual_series_candidates(&transactions, &[]);
        let amount = candidates.first().map_or(0, |first| first.amount_cents);
        assert_eq!(amount, case["median"], "{case}");
    }
}

#[test]
fn manual_series() {
    for case in golden_cases(FILE, "manualSeries") {
        let manual = ManualSeries {
            id: "id-1".to_owned(),
            label: "Verein".to_owned(),
            category_id: Some("cat-a".to_owned()),
            cadence: Cadence::from_stored(text(&case["cadence"])),
            amount_cents: -1500,
            next_date: date(text(&case["nextDate"])),
        };
        let series = RecurringSeries::from(&manual);
        let actual = json!({
            "cadence": case["cadence"],
            "nextDate": case["nextDate"],
            "merchantKey": series.merchant_key,
            "seriesCadence": series.cadence.name(),
            "lastDate": series.last_date.to_string(),
            "nextExpectedDate": series.next_expected_date.to_string(),
        });
        assert_eq!(actual, case);
        assert_eq!(series.manual_id(), Some("id-1"));
        assert!(series.is_active);
    }
}
