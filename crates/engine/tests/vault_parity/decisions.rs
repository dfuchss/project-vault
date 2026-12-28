//! Classifying everything again on both sides, without and with the embedding model.

use serde_json::{Value, json};
use vault_classification::{Embedder, NoopEmbedder};
use vault_protocol::RerunScope;
use vault_store::Vault;

use crate::{Exchange, Sections, comparison::Report, everything};

pub(crate) fn compare(exchange: &Exchange, report: &mut Report) {
    for name in ["kept", "fresh"] {
        let expected = Exchange::read(&exchange.kotlin, &format!("{name}.json"));
        let actual = classify_again(exchange, name, NoopEmbedder);
        let check = format!("C {name} suggestions, no model:");
        report.compare(&check, &expected, &actual);
        let decisions = actual["decisions"].as_array().unwrap().iter();
        let suggestions = decisions.filter(|item| !item["suggestion"].is_null());
        println!("= {check} {} suggestions", suggestions.count());
    }
    compare_with_model(exchange, report);
    let engine = exchange.open("kept.pvault", NoopEmbedder);
    exchange.write("kept-read.json", everything(exchange, &engine));
    engine.close().unwrap();
}

#[cfg(feature = "bundled-model")]
fn compare_with_model(exchange: &Exchange, report: &mut Report) {
    for name in ["kept-model", "fresh-model"] {
        let expected = Exchange::read(&exchange.kotlin, &format!("{name}.json"));
        let actual = classify_again(exchange, name, vault_classification::BundledEmbedder);
        compare_suggestions(name, &expected, &actual, report);
    }
}

#[cfg(not(feature = "bundled-model"))]
fn compare_with_model(_: &Exchange, _: &mut Report) {
    println!("= C with the model: SKIPPED, needs --features bundled-model");
}

/// The `fresh` runs drop the stored suggestions first, so that all are made anew.
fn classify_again(exchange: &Exchange, name: &str, embedder: impl Embedder + 'static) -> Sections {
    let engine = exchange.open(&format!("{name}.pvault"), embedder);
    let transactions = || {
        let vault = Vault::open(engine.path()).unwrap();
        let accounts = vault.accounts().unwrap().into_iter();
        let rows = accounts.flat_map(|account| vault.transactions(&account.id).unwrap());
        rows.collect::<Vec<_>>()
    };
    assert_eq!(engine.embedding_available(), name.ends_with("model"));
    if name.starts_with("fresh") {
        let vault = Vault::open(engine.path()).unwrap();
        for row in transactions() {
            vault.clear_suggestion(&row.id).unwrap();
        }
    }
    let counts = engine.rerun_counts().unwrap();
    let scope = RerunScope::AllExceptManual;
    let outcome = engine.rerun_classification(scope, &|_| ()).unwrap();
    assert!(!outcome.classification.embedding_failed);
    let counts = json!([{
        "candidates": counts.all_except_manual,
        "uncategorized": counts.uncategorized,
        "cleared": outcome.cleared,
        "committed": outcome.classification.committed,
        "suggested": outcome.classification.suggested,
    }]);
    let decisions: Value = transactions()
        .into_iter()
        .map(|row| {
            json!({
                "id": row.id,
                "category": row.category_id,
                "source": row.category_source.map(vault_store::CategorySource::name),
                "suggestion": row.suggested_category_id,
            })
        })
        .collect();
    engine.close().unwrap();
    Sections::from_iter([
        ("counts".to_owned(), counts),
        ("decisions".to_owned(), decisions),
    ])
}

/// Categories must match, while a few suggestions may differ: the apps use different versions of
/// ONNX Runtime, which round differently.
#[cfg(feature = "bundled-model")]
fn compare_suggestions(name: &str, expected: &Sections, actual: &Sections, report: &mut Report) {
    let decisions = |sections: &Sections| sections["decisions"].as_array().unwrap().clone();
    let (mut expected, mut actual) = (decisions(expected), decisions(actual));
    let (mut in_category, mut in_presence, mut kotlin, mut rust) = (0, 0, 0, 0);
    for (expected, actual) in expected.iter_mut().zip(&mut actual) {
        let suggestion = |item: &mut Value| item["suggestion"].take();
        let (expected, actual) = (suggestion(expected), suggestion(actual));
        kotlin += usize::from(!expected.is_null());
        rust += usize::from(!actual.is_null());
        if expected.is_null() != actual.is_null() {
            in_presence += 1;
        } else if expected != actual {
            in_category += 1;
        }
    }
    report.compare_items(&format!("C {name}: categories"), &expected, &actual);
    println!(
        "= C {name}: suggestions: {kotlin} in Kotlin, {rust} in Rust, {} differ: \
         {in_category} in category, {in_presence} only in presence",
        in_category + in_presence
    );
}
