//! Importing real statements with one app and then again with the other: the second import must
//! add nothing.

use std::path::Path;

use serde_json::{Value, json};
use vault_classification::NoopEmbedder;
use vault_engine::Engine;
use vault_protocol::{AccountType, Bank, NewAccountInput, PreviewContent};
use vault_store::Vault;

use crate::{Exchange, Sections, comparison::Report};

/// Imports after Kotlin into its vault, and first into a new one that Kotlin gets next.
pub(crate) fn import(exchange: &Exchange) {
    let files = Exchange::read(&exchange.kotlin, "statements.json");
    let files = files["files"].as_array().unwrap();
    exchange.write("supported.json", supported(exchange, files));
    for (vault, result) in [
        (
            exchange.kotlin.join("first-kotlin.pvault"),
            "second-rust.json",
        ),
        (exchange.rust.join("first-rust.pvault"), "first-rust.json"),
    ] {
        exchange.write(result, import_into(&vault, files));
    }
}

pub(crate) fn compare(exchange: &Exchange, report: &mut Report) {
    let (kotlin, rust) = (&exchange.kotlin, &exchange.rust);
    report.compare(
        "E statement",
        &Exchange::read(kotlin, "statements.json"),
        &Exchange::read(rust, "supported.json"),
    );
    let first = [
        Exchange::read(kotlin, "first-kotlin.json"),
        Exchange::read(rust, "first-rust.json"),
    ];
    report.compare("E first", &first[0], &first[1]);
    for (check, folder, file) in [
        ("E Rust after Kotlin", rust, "second-rust.json"),
        ("E Kotlin after Rust", kotlin, "second-kotlin.json"),
    ] {
        let imports = Exchange::read(folder, file);
        let imports = imports["imports"].as_array().unwrap();
        let sum = |field: &str| -> i64 { imports.iter().filter_map(|it| it[field].as_i64()).sum() };
        let is_own = |it: &&Value| it["account"].as_str().unwrap().starts_with("file ");
        let own = imports.iter().filter(is_own);
        let entries: i64 = own.filter_map(|it| it["entries"].as_i64()).sum();
        println!("= {check}: {entries} entries in the accounts of one file each");
        let differing = imports.iter().filter(|it| it["added"] != 0).count();
        println!("= {check}: {} entries added", sum("added"));
        report.result(check, imports.len(), differing);
    }
}

/// Whether Rust reads each file as a statement of each bank and account type.
fn supported(exchange: &Exchange, files: &[Value]) -> Sections {
    let vault = exchange.rust.join("supported.pvault");
    let engine = Engine::create(&vault, std::sync::Arc::new(NoopEmbedder)).unwrap();
    let items: Value = files
        .iter()
        .map(|file| {
            let name = format!("{} {}", file["bank"], file["type"]);
            let account = account(&engine, &name, file);
            let path = file["path"].as_str().unwrap().into();
            let review = engine.review_import(&account, &[path], &|_| ()).unwrap();
            let mut item = file.clone();
            item["isSupported"] = review.failures.is_empty().into();
            item
        })
        .collect();
    Sections::from_iter([("files".to_owned(), items)])
}

/// Repeats `importInto` in `VaultParityTest.kt`.
fn import_into(vault: &Path, files: &[Value]) -> Sections {
    let engine = Engine::create(vault, std::sync::Arc::new(NoopEmbedder)).unwrap();
    let mut imports = Vec::new();
    for (index, file) in files.iter().enumerate() {
        if file["isSupported"] != true {
            continue;
        }
        let text = |field: &str| file[field].as_str().unwrap();
        let shared = format!("all {} {}", text("bank"), text("type"));
        for name in [format!("file {index}"), shared] {
            let id = account(&engine, &name, file);
            let before = entries(&engine, &id);
            let path = text("path").into();
            let review = engine.review_import(&id, &[path], &|_| ()).unwrap();
            assert_eq!(review.failures.len(), 0);
            let is_empty = review.files.iter().all(|file| match &file.content {
                PreviewContent::Transactions { rows, .. } => rows.is_empty(),
                PreviewContent::Depot { positions, .. } => positions.is_empty(),
            });
            engine.commit_import(review.id, &|_| ()).unwrap();
            let after = entries(&engine, &id);
            assert!(is_empty || after > 0);
            imports.push(json!({ "account": name, "added": after - before, "entries": after }));
        }
    }
    engine.close().unwrap();
    Sections::from_iter([("imports".to_owned(), imports.into())])
}

/// The account of this name, which is added if it is missing.
fn account(engine: &Engine, name: &str, file: &Value) -> String {
    let mut accounts = engine.overview().unwrap().accounts.into_iter();
    let existing = accounts.find(|account| account.name == name);
    existing.map_or_else(
        || {
            let input = NewAccountInput {
                name: name.to_owned(),
                bank: Bank::from_name(file["bank"].as_str().unwrap()).unwrap(),
                account_type: AccountType::from_name(file["type"].as_str().unwrap()).unwrap(),
                iban: String::new(),
                owner_ids: Vec::new(),
            };
            engine.add_account(&input).unwrap()
        },
        |account| account.id,
    )
}

/// The transactions and positions of an account.
fn entries(engine: &Engine, account: &str) -> i64 {
    let vault = Vault::open(engine.path()).unwrap();
    let dates = vault.valuation_dates(account).unwrap().into_iter();
    let positions = dates.map(|date| {
        let holdings = vault.holdings_for_valuation_date(account, date).unwrap();
        i64::try_from(holdings.len()).unwrap()
    });
    vault.transaction_count(account).unwrap() + positions.sum::<i64>()
}
