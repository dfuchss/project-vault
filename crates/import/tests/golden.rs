//! Compares this crate with fixed reference results (`fixtures/golden/import.json`), exported once
//! from app version 0.5. The content hashes among them are the ones vaults store.

// The lint exception for tests does not cover their helper functions.
#![allow(clippy::unwrap_used)]

mod common;

use std::path::PathBuf;

use common::LineDifferences;
use serde_json::Value;
use vault_import::{
    CsvDocument, ParsedTransaction, PdfDocument, SourceDocument, amount_to_cents,
    currency_amount_to_cents, decimal, find_date, is_amount, is_currency_amount,
};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name)
}

fn golden_cases(section: &str) -> Vec<Value> {
    let json = std::fs::read_to_string(fixture("golden/import.json")).unwrap();
    let golden: Value = serde_json::from_str(&json).unwrap();
    golden[section].as_array().unwrap().clone()
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap()
}

#[test]
fn content_hashes_and_coarse_keys() {
    for expected in golden_cases("transactions") {
        let optional = |key: &str| expected[key].as_str().map(str::to_owned);
        let transaction = ParsedTransaction {
            booking_date: text(&expected["bookingDate"]).parse().unwrap(),
            value_date: optional("valueDate").map(|date| date.parse().unwrap()),
            amount_cents: expected["amountCents"].as_i64().unwrap(),
            counterparty: optional("counterparty"),
            purpose: text(&expected["purpose"]).to_owned(),
            raw_text: text(&expected["rawText"]).to_owned(),
            booking_type: optional("bookingType"),
        };
        assert_eq!(common::transaction(&transaction), expected);
    }
}

#[test]
fn german_formats() {
    for expected in golden_cases("germanFormats") {
        let input = text(&expected["input"]);
        let actual = serde_json::json!({
            "input": input,
            "isAmount": is_amount(input),
            "isCurrencyAmount": is_currency_amount(input),
            "amountCents": amount_to_cents(input).ok(),
            "currencyAmountCents": currency_amount_to_cents(input).ok(),
            "decimal": decimal(input).ok().map(|value| value.to_string()),
            "date": find_date(input).map(|date| date.to_string()),
        });
        assert_eq!(actual, expected);
    }
}

#[test]
fn csv_files() {
    for case in golden_cases("csv") {
        let content = text(&case["text"]);
        let bytes: Vec<u8> = if case["charset"] == "ISO-8859-1" {
            content.chars().map(|c| u8::try_from(c).unwrap()).collect()
        } else {
            content.as_bytes().to_vec()
        };
        let document = SourceDocument::Csv(CsvDocument::from_bytes(&bytes));
        assert_eq!(
            common::parsed(&document),
            case["parsed"],
            "{}",
            case["name"]
        );
    }
}

#[test]
fn pdf_files() {
    for case in golden_cases("pdf") {
        let name = text(&case["file"]);
        let bytes = std::fs::read(fixture("pdf").join(name)).unwrap();
        let pdf = PdfDocument::from_bytes(&bytes).unwrap();
        let lines = common::lines(&pdf);
        let differences = LineDifferences::between(&case["lines"], &lines);
        assert!(differences.reference_tokens > 0);
        assert_eq!(
            (differences.texts, differences.positions),
            (0, 0),
            "{name}: {lines:#}"
        );
        assert_eq!(
            common::parsed(&SourceDocument::Pdf(pdf)),
            case["parsed"],
            "{name}"
        );
    }
}
