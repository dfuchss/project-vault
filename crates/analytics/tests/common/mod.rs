//! Shared by the test files.

// Not every test file uses every helper, and the lint exception for tests does not cover helpers.
#![allow(dead_code, clippy::unwrap_used)]

use jiff::{ToSpan, civil::Date};
use serde_json::Value;
use vault_analytics::{Cadence, RecurringSeries, Transaction};
use vault_protocol::CategoryKind;

pub(crate) fn date(text: &str) -> Date {
    text.parse().unwrap()
}

/// `date` plus a number of calendar months.
pub(crate) fn months_after(start: &str, months: i32) -> Date {
    date(start) + months.months()
}

pub(crate) fn transaction(amount_cents: i64, date: Date, counterparty: &str) -> Transaction {
    Transaction {
        account_id: "giro".to_owned(),
        amount_cents,
        date,
        category_id: None,
        kind: None,
        counterparty: Some(counterparty.to_owned()),
    }
}

pub(crate) fn categorized(
    amount_cents: i64,
    day: &str,
    category_id: &str,
    kind: CategoryKind,
) -> Transaction {
    Transaction {
        category_id: Some(category_id.to_owned()),
        kind: Some(kind),
        ..transaction(amount_cents, date(day), "")
    }
}

/// The same charge every month from `start` on.
pub(crate) fn monthly(
    amount_cents: i64,
    start: &str,
    months: i32,
    counterparty: &str,
) -> Vec<Transaction> {
    (0..months)
        .map(|month| transaction(amount_cents, months_after(start, month), counterparty))
        .collect()
}

/// A running series without a history.
pub(crate) fn series(
    key: &str,
    cadence: Cadence,
    amount_cents: i64,
    last: &str,
    next: &str,
) -> RecurringSeries {
    RecurringSeries {
        merchant_key: key.to_owned(),
        label: key.to_owned(),
        category_id: None,
        cadence,
        typical_amount_cents: amount_cents,
        last_date: date(last),
        next_expected_date: date(next),
        occurrences: 3,
        is_active: true,
        amount_change: None,
        levels_cents: Vec::new(),
    }
}

/// The non-empty section of a file in `fixtures/golden`.
pub(crate) fn golden_cases(file: &str, section: &str) -> Vec<Value> {
    let path = format!(
        "{}/../../fixtures/golden/{file}",
        env!("CARGO_MANIFEST_DIR")
    );
    let golden: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let cases = golden[section].as_array().unwrap().clone();
    assert_ne!(cases.len(), 0, "{section} is empty");
    cases
}

pub(crate) fn text(value: &Value) -> &str {
    value.as_str().unwrap()
}

pub(crate) fn optional_text(value: &Value) -> Option<String> {
    (!value.is_null()).then(|| text(value).to_owned())
}

pub(crate) fn optional_date(value: &Value) -> Option<Date> {
    (!value.is_null()).then(|| date(text(value)))
}

pub(crate) fn array(value: &Value) -> &[Value] {
    value.as_array().unwrap()
}

pub(crate) fn golden_transactions(value: &Value) -> Vec<Transaction> {
    let read = |value: &Value| Transaction {
        account_id: String::new(),
        amount_cents: value["amountCents"].as_i64().unwrap(),
        date: date(text(&value["date"])),
        category_id: optional_text(&value["categoryId"]),
        kind: optional_text(&value["kind"]).map(|name| CategoryKind::from_name(&name).unwrap()),
        counterparty: optional_text(&value["counterparty"]),
    };
    array(value).iter().map(read).collect()
}
