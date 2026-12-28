//! Compares this crate with the Kotlin app on real statements, for `scripts/statement-parity.sh`.
//!
//! The files are private: only their number, bank and type, the result and counts may be printed.
//! So nothing here may panic with a value, and no file name may show up.

// The lint exception for tests does not cover their helper functions.
#![allow(clippy::unwrap_used, clippy::print_stdout)]

mod common;

use std::{
    env, fs, panic,
    path::{Path, PathBuf},
};

use common::LineDifferences;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use vault_import::SourceDocument;

struct Comparison {
    template: String,
    different_fields: usize,
    lines: LineDifferences,
}

#[test]
fn real_statements() {
    let (Some(samples), Some(reference)) = (
        env::var_os("PROJECT_VAULT_SAMPLES"),
        env::var_os("PROJECT_VAULT_PARITY_DIR"),
    ) else {
        return;
    };
    // A panic message could quote a statement.
    panic::set_hook(Box::new(|_| {}));
    let compared = panic::catch_unwind(|| compare_all(Path::new(&samples), Path::new(&reference)));
    drop(panic::take_hook());
    let different = compared.expect("the comparison itself must not fail");
    assert_eq!(different, 0, "files that differ from Kotlin");
}

/// Returns the number of files with a different result.
fn compare_all(samples: &Path, reference: &Path) -> usize {
    let (mut identical, mut different, mut skipped) = (0, 0, 0);
    for (number, file) in sample_files(samples).iter().enumerate() {
        let json = fs::read_to_string(reference.join(format!("{number}.json"))).unwrap();
        let expected: Value = serde_json::from_str(&json).unwrap();
        let actual = panic::catch_unwind(|| parse(file)).unwrap_or(json!({ "error": "panic" }));
        let comparison = compare(&expected, &actual);
        if comparison.different_fields == 0 && is_skipped(&expected) {
            skipped += 1;
            continue;
        }
        let is_identical = comparison.different_fields == 0;
        *(if is_identical {
            &mut identical
        } else {
            &mut different
        }) += 1;
        println!(
            "#{number} {}: {}, {} fields differ, of {} tokens {} texts and {} positions differ",
            comparison.template,
            if is_identical { "pass" } else { "FAIL" },
            comparison.different_fields,
            comparison.lines.reference_tokens,
            comparison.lines.texts,
            comparison.lines.positions,
        );
    }
    println!("{identical} identical, {different} different, {skipped} skipped (not supported)");
    different
}

/// Both sides number the files by the order of their content hashes.
fn sample_files(folder: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_file() && is_statement_format(path))
        .collect();
    files.sort_by_cached_key(|path| Sha256::digest(fs::read(path).unwrap()));
    files
}

fn is_statement_format(path: &Path) -> bool {
    path.extension().is_some_and(|extension| {
        extension.eq_ignore_ascii_case("pdf") || extension.eq_ignore_ascii_case("csv")
    })
}

fn parse(file: &Path) -> Value {
    let Ok(document) = SourceDocument::read(file) else {
        return json!({ "error": "unreadable" });
    };
    let mut parsed = common::parsed(&document);
    if let SourceDocument::Pdf(pdf) = &document {
        parsed["lines"] = common::lines(pdf);
    }
    parsed
}

/// Whether Kotlin does not support the file either.
fn is_skipped(expected: &Value) -> bool {
    expected["error"] == "unsupported" || expected["error"] == "unreadable"
}

fn compare(expected: &Value, actual: &Value) -> Comparison {
    let template = ["statement", "depot"]
        .iter()
        .find_map(|kind| expected[kind]["templateId"].as_str());
    let different_fields = ["statement", "depot", "error"]
        .iter()
        .map(|key| count_differences(&expected[key], &actual[key]))
        .sum();
    Comparison {
        template: template.unwrap_or("no statement").to_owned(),
        different_fields,
        lines: LineDifferences::between(&expected["lines"], &actual["lines"]),
    }
}

/// Counts the plain values that are not equal.
fn count_differences(expected: &Value, actual: &Value) -> usize {
    match (expected, actual) {
        (Value::Object(expected), Value::Object(actual)) => {
            let missing = actual.keys().filter(|key| !expected.contains_key(*key));
            let compared = expected.iter().map(|(key, value)| {
                count_differences(value, actual.get(key).unwrap_or(&json!("missing")))
            });
            compared.sum::<usize>() + missing.count()
        }
        (Value::Array(expected), Value::Array(actual)) => {
            let compared = expected.iter().zip(actual);
            let differences =
                compared.map(|(expected, actual)| count_differences(expected, actual));
            differences.sum::<usize>() + expected.len().abs_diff(actual.len())
        }
        _ => usize::from(expected != actual),
    }
}
