//! Exchanges real vault files with the Kotlin app; the other half is `VaultExchangeTest.kt`.
//!
//! ```sh
//! export VAULT_EXCHANGE_DIR=$(mktemp -d)
//! cargo test -p vault-store -- --ignored write_a_vault_for_kotlin
//! ./gradlew :core:data:test --tests '*VaultExchangeTest*'
//! cargo test -p vault-store -- --ignored read_the_vault_written_by_kotlin
//! ```

use std::path::PathBuf;

use jiff::civil::date;
use vault_protocol::{AccountType, CategoryKind};
use vault_store::{
    BatchKind, Cadence, CategorySource, NewAccount, NewCategory, NewHolding, NewImportBatch,
    NewManualRecurring, NewRule, NewTransaction, RuleSource, Vault,
};

use crate::{
    kotlin_vault::assert_kotlin_vault,
    support::{batch, holding, transaction},
};

fn exchange_file(name: &str) -> PathBuf {
    let folder = std::env::var_os("VAULT_EXCHANGE_DIR").expect("VAULT_EXCHANGE_DIR is not set");
    PathBuf::from(folder).join(name)
}

#[test]
#[ignore = "exchanges files with the Kotlin app"]
fn read_the_vault_written_by_kotlin() {
    let vault = Vault::open(&exchange_file("kotlin.pvault")).unwrap();
    assert_kotlin_vault(&vault);

    // What the Kotlin app added to the vault of the other test.
    let vault = Vault::open(&exchange_file("rust.pvault")).unwrap();
    assert_eq!(vault.profiles().unwrap()[2].name, "Carol");
}

#[test]
#[ignore = "exchanges files with the Kotlin app"]
fn write_a_vault_for_kotlin() {
    let vault = Vault::create(&exchange_file("rust.pvault"), "EUR").unwrap();
    write_categories(&vault);
    write_giro(&vault);
    write_depot(&vault);
    vault
        .set_recurring_override("SATURN", Some("Apple Care"), false)
        .unwrap();
    vault.set_recurring_override("KARTE", None, true).unwrap();
    vault
        .add_manual_recurring(&NewManualRecurring {
            label: "Gym",
            category_id: None,
            cadence: Cadence::Monthly,
            amount_cents: -3_490,
            next_date: date(2026, 9, 1),
        })
        .unwrap();
    vault.set_setting("threshold", "0.51").unwrap();
    vault.close().unwrap();
}

fn write_categories(vault: &Vault) {
    vault
        .insert_category(&NewCategory {
            id: "cat-other",
            name: "Sonstiges",
            kind: CategoryKind::Expense,
            color: None,
            is_system: true,
        })
        .unwrap();
    let events = vault
        .add_category("Events", CategoryKind::Expense, "#C2185B")
        .unwrap();
    vault
        .disable_category(&events, "cat-other", "cat-other")
        .unwrap();
    for (keyword, category_id, priority, source) in [
        ("REWE", "cat-other", 0, RuleSource::Seed),
        ("KINO", &events, 100, RuleSource::User),
    ] {
        vault
            .add_rule(&NewRule {
                keyword,
                category_id,
                priority,
                source,
            })
            .unwrap();
    }
    vault.suppress_rule("Müller", "cat-other").unwrap();
}

fn write_giro(vault: &Vault) {
    let alice = vault.add_profile("Alice", Some("#E45858")).unwrap();
    let bob = vault.add_profile("Bob", None).unwrap();
    let giro = vault
        .add_account(&NewAccount {
            institution: Some("DKB"),
            iban: Some("DE00 0000"),
            owner_profile_ids: &[&alice, &bob],
            ..NewAccount::new("Giro", AccountType::Giro)
        })
        .unwrap();
    let import = NewImportBatch {
        source_name: "august.pdf".to_owned(),
        institution: Some("DKB".to_owned()),
        statement_number: Some("8/2026".to_owned()),
        period_start: Some(date(2026, 7, 31)),
        period_end: Some(date(2026, 8, 7)),
        ..batch(BatchKind::Transactions, 3_184_207)
    };
    let import = vault.create_batch(&giro, &import).unwrap();
    let pub_visit = NewTransaction {
        booking_date: date(2026, 8, 6),
        value_date: Some(date(2026, 8, 5)),
        counterparty: Some("O'Brien".to_owned()),
        purpose: "Zeile 1\nZeile 2; ß€😀".to_owned(),
        ..transaction(6, -3_145, "hash-1")
    };
    let salary = NewTransaction {
        booking_date: date(2026, 8, 7),
        value_date: None,
        counterparty: None,
        purpose: String::new(),
        booking_type: None,
        ..transaction(7, 250_000, "hash-2")
    };
    vault
        .insert_transactions(&giro, Some(&import), &[pub_visit, salary])
        .unwrap();
    let stored = vault.transactions(&giro).unwrap();
    vault
        .set_suggested_category(&stored[0].id, "cat-other")
        .unwrap();
    vault
        .set_transaction_category(
            &stored[1].id,
            Some("cat-other"),
            Some(CategorySource::Manual),
        )
        .unwrap();
}

fn write_depot(vault: &Vault) {
    let depot = vault
        .add_account(&NewAccount {
            institution: Some("ING"),
            ..NewAccount::new("Depot", AccountType::Depot)
        })
        .unwrap();
    vault.set_live_quotes_enabled(&depot, true).unwrap();
    let position = NewHolding {
        isin: Some("DE0000000001".to_owned()),
        wkn: Some("000001".to_owned()),
        price_text: Some("25,20 EUR".to_owned()),
        ..holding("ACME", "2.50000", 6_300)
    };
    for (kind, day, quote_at) in [
        (BatchKind::Depot, date(2026, 7, 31), None),
        (BatchKind::Live, date(2026, 8, 9), Some(1_786_132_583_000)),
    ] {
        let snapshot = vault.create_batch(&depot, &batch(kind, 6_300)).unwrap();
        let position = NewHolding {
            quote_at,
            ..position.clone()
        };
        vault
            .store_depot_snapshot(&depot, Some(day), Some(&snapshot), &[position])
            .unwrap();
    }
}
