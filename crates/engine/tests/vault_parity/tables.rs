//! Comparing the database files row by row, as Kotlin's `databaseContent` read them without either
//! app: what opening a vault changed, and whether both apps leave the same file.

use std::collections::{BTreeMap, HashSet};

use serde_json::{Value, json};

use crate::{Exchange, Sections, comparison::Report};

/// The tables whose rows belong to an account.
const ACCOUNT_TABLES: [&str; 4] = ["txn", "holding", "importBatch", "accountOwner"];
/// Both are results of a check and not a table.
const PRAGMAS: [&str; 2] = ["integrity_check", "foreign_key_check"];

pub(crate) fn compare(exchange: &Exchange, report: &mut Report) {
    let read = |name| Exchange::read(&exchange.kotlin, name);
    let untouched = read("untouched.json");
    let rust = read("rust-read-tables.json");
    print_changes("Kotlin", &untouched, &read("read-tables.json"));
    print_changes("Rust", &untouched, &rust);
    check_nothing_lost(&untouched, &rust, report);
    for (name, tables) in [
        ("opening", &rust),
        ("re-running", &read("rust-kept-tables.json")),
    ] {
        let ok = [json!({ "integrity_check": "ok" })];
        let results = |pragma: &str| tables[pragma].as_array().unwrap().as_slice();
        let check = format!("A integrity_check after {name}");
        report.compare_items(&check, &ok, results(PRAGMAS[0]));
        let check = format!("A foreign_key_check after {name}");
        report.compare_items(&check, &[], results(PRAGMAS[1]));
    }
    let kotlin = without_random_ids(read("read-tables.json"));
    report.compare("A table", &kotlin, &without_random_ids(rust));
}

/// Seeding gives a new rule a random id and the current time.
fn without_random_ids(mut tables: Sections) -> Sections {
    for rule in tables["categoryRule"].as_array_mut().unwrap() {
        let rule = rule.as_object_mut().unwrap();
        rule.remove("id");
        rule.remove("createdAt");
    }
    tables
}

fn print_changes(app: &str, before: &Sections, after: &Sections) {
    let dangling = before["foreign_key_check"].as_array().unwrap().len();
    println!("= A opened by {app}: {dangling} dangling references before");
    for (table, rows) in after {
        let Some(old) = before.get(table) else {
            println!("=     {table}: table added");
            continue;
        };
        if PRAGMAS.contains(&table.as_str()) {
            continue;
        }
        let changes = Changes::between(table, old, rows);
        if changes != Changes::default() {
            println!(
                "=     {table}: {} rows removed, {} added, {} changed, {} columns added",
                changes.removed.len(),
                changes.added,
                changes.changed,
                changes.new_columns,
            );
        }
    }
}

/// Neither a row of an existing account may vanish nor any of its values change.
fn check_nothing_lost(before: &Sections, after: &Sections, report: &mut Report) {
    let accounts = before["account"].as_array().unwrap().iter();
    let accounts: HashSet<&Value> = accounts.map(|account| &account["id"]).collect();
    for table in ACCOUNT_TABLES {
        let changes = Changes::between(table, &before[table], &after[table]);
        let of_existing = changes.removed.iter();
        let lost = of_existing
            .filter(|row| accounts.contains(&row["accountId"]))
            .count();
        let rows = before[table].as_array().unwrap().len();
        let check = format!("A nothing lost in {table}");
        report.result(&check, rows, lost + changes.changed + changes.added);
    }
}

#[derive(Default, PartialEq)]
struct Changes {
    removed: Vec<Value>,
    added: usize,
    changed: usize,
    new_columns: usize,
}

impl Changes {
    fn between(table: &str, before: &Value, after: &Value) -> Self {
        let by_key = |rows: &Value| -> BTreeMap<String, Value> {
            let rows = rows.as_array().unwrap().iter();
            rows.map(|row| (key(table, row), row.clone())).collect()
        };
        let (before, mut after) = (by_key(before), by_key(after));
        let mut changes = Self::default();
        for (key, old) in before {
            let Some(new) = after.remove(&key) else {
                changes.removed.push(old);
                continue;
            };
            let (old, new) = (old.as_object().unwrap(), new.as_object().unwrap());
            changes.changed += usize::from(old.iter().any(|(column, value)| new[column] != *value));
            changes.new_columns = new.len() - old.len();
        }
        changes.added = after.len();
        changes
    }
}

/// The primary key of a row.
fn key(table: &str, row: &Value) -> String {
    let columns: &[&str] = match table {
        "accountOwner" => &["accountId", "profileId"],
        "recurringOverride" => &["merchantKey"],
        "vaultSetting" => &["key"],
        "ruleSuppression" => &["keyword", "categoryId"],
        _ => &["id"],
    };
    columns
        .iter()
        .map(|column| row[column].to_string())
        .collect()
}
