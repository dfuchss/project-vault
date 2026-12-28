//! Comparing two lists of items and describing the differences without quoting any value.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use crate::Sections;

/// Prints the result of each check and counts the mismatches.
#[derive(Default)]
pub(crate) struct Report {
    mismatches: usize,
}

impl Report {
    pub(crate) const fn mismatches(&self) -> usize {
        self.mismatches
    }

    /// Compares the sections of the same name; one that only one side has is a mismatch.
    pub(crate) fn compare(&mut self, group: &str, expected: &Sections, actual: &Sections) {
        let names: BTreeSet<&String> = expected.keys().chain(actual.keys()).collect();
        for name in names {
            let check = format!("{group} {name}");
            self.compare_items(&check, items(expected.get(name)), items(actual.get(name)));
        }
    }

    pub(crate) fn compare_items(&mut self, check: &str, expected: &[Value], actual: &[Value]) {
        let mut differences = Differences::default();
        let differing = expected
            .iter()
            .zip(actual)
            .filter(|(expected, actual)| differences.collect("", expected, actual))
            .count()
            + expected.len().abs_diff(actual.len());
        self.result(check, expected.len(), differing);
        if differing > 0 {
            if expected.len() != actual.len() {
                println!("=     {} items in Rust or after", actual.len());
            } else if sorted(expected) == sorted(actual) {
                println!("=     order only");
            }
            differences.print();
        }
    }

    pub(crate) fn result(&mut self, check: &str, compared: usize, differing: usize) {
        self.mismatches += usize::from(differing > 0);
        let word = if differing == 0 { "match" } else { "MISMATCH" };
        println!("= {check}: {word}, {compared} compared, {differing} differ");
    }
}

fn items(section: Option<&Value>) -> &[Value] {
    section.and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

fn sorted(items: &[Value]) -> Vec<String> {
    let mut texts: Vec<String> = items.iter().map(Value::to_string).collect();
    texts.sort_unstable();
    texts
}

/// How often which field differs in which way. Field names come from the code or the schema.
#[derive(Default)]
struct Differences(BTreeMap<(String, &'static str), usize>);

impl Differences {
    /// Returns whether the values differ.
    fn collect(&mut self, path: &str, expected: &Value, actual: &Value) -> bool {
        match (expected, actual) {
            (Value::Object(expected), Value::Object(actual)) => {
                let names: BTreeSet<&String> = expected.keys().chain(actual.keys()).collect();
                let mut differs = false;
                for name in names {
                    let value = |side: &Sections| side.get(name).cloned().unwrap_or_default();
                    let path = format!("{path}.{name}");
                    differs |= self.collect(&path, &value(expected), &value(actual));
                }
                differs
            }
            (Value::Array(expected), Value::Array(actual)) => {
                let mut differs = expected.len() != actual.len();
                if differs {
                    self.add(path, "number of items");
                }
                for (expected, actual) in expected.iter().zip(actual) {
                    differs |= self.collect(&format!("{path}[]"), expected, actual);
                }
                differs
            }
            _ => {
                let kind = difference(expected, actual);
                kind.inspect(|kind| self.add(path, kind)).is_some()
            }
        }
    }

    fn add(&mut self, path: &str, kind: &'static str) {
        *self.0.entry((path.to_owned(), kind)).or_default() += 1;
    }

    fn print(&self) {
        for ((path, kind), count) in &self.0 {
            println!("=     {path}: {kind}, {count} times");
        }
    }
}

/// The kind of a difference, or `None` without one.
fn difference(expected: &Value, actual: &Value) -> Option<&'static str> {
    if expected == actual {
        return None;
    }
    if expected.is_null() || actual.is_null() {
        return Some("null against a value");
    }
    if let (Some(expected), Some(actual)) = (expected.as_i64(), actual.as_i64()) {
        return Some(match expected.abs_diff(actual) {
            1 => "off by 1",
            2..=100 => "off by up to 100",
            _ if expected.signum() != actual.signum() => "another sign",
            _ => "off by more than 100",
        });
    }
    if let (Some(expected), Some(actual)) = (expected.as_f64(), actual.as_f64()) {
        return number_difference(expected, actual);
    }
    if let (Some(expected), Some(actual)) = (expected.as_str(), actual.as_str()) {
        return Some(if expected.trim() == actual.trim() {
            "outer white space"
        } else if expected.to_lowercase() == actual.to_lowercase() {
            "upper and lower case"
        } else {
            "another text"
        });
    }
    Some("another type")
}

/// The scores of the models may differ in the last digits: the two languages compute logarithms
/// and exponentials differently.
fn number_difference(expected: f64, actual: f64) -> Option<&'static str> {
    let distance = (expected - actual).abs();
    if distance <= 1e-6 * expected.abs().max(1.0) {
        None
    } else if distance <= 1e-3 {
        Some("off by up to 0.001")
    } else {
        Some("off by more than 0.001")
    }
}

#[test]
fn differences_are_found_and_described_without_values() {
    let expected = json!({ "a": -5, "b": null, "c": [1.0, 2.0], "d": "Text", "e": 7 });
    let actual = json!({ "a": -4, "b": 3, "c": [1.000_000_001, 2.5], "d": "text", "e": 7 });
    let mut differences = Differences::default();
    assert!(differences.collect("", &expected, &actual));
    let found: Vec<(&str, &str)> = differences
        .0
        .keys()
        .map(|(path, kind)| (path.as_str(), *kind))
        .collect();
    let described = [
        (".a", "off by 1"),
        (".b", "null against a value"),
        (".c[]", "off by more than 0.001"),
        (".d", "upper and lower case"),
    ];
    assert_eq!(found, described);
    assert!(!Differences::default().collect("", &expected, &expected));
}

#[test]
fn a_missing_item_and_another_order_are_mismatches() {
    let items = [json!(1), json!(2)];
    let reversed = [json!(2), json!(1)];
    for (actual, mismatches) in [(&items[..], 0), (&items[..1], 1), (&reversed[..], 1)] {
        let mut report = Report::default();
        report.compare_items("sample", &items, actual);
        assert_eq!(report.mismatches(), mismatches);
    }
}
