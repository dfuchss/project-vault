use jiff::civil::date;
use vault_protocol::CategoryKind;
use vault_store::{
    Cadence, CategorySource, NewCategory, NewManualRecurring, NewRule, RuleSource, Vault,
};

use crate::support::{TestVault, add_giro, transaction};

fn insert_built_in(vault: &Vault, id: &str, kind: CategoryKind) {
    vault
        .insert_category(&NewCategory {
            id,
            name: id,
            kind,
            color: None,
            is_system: true,
        })
        .unwrap();
}

fn category_of(vault: &Vault, account: &str, dedup_hash: &str) -> Option<String> {
    let transactions = vault.transactions(account).unwrap();
    let mut matching = transactions
        .into_iter()
        .filter(|transaction| transaction.dedup_hash == dedup_hash);
    matching.next().unwrap().category_id
}

#[test]
fn deleting_a_category_clears_every_reference() {
    let test = TestVault::new();
    let vault = &test.vault;
    let account = add_giro(vault);
    let category = vault
        .add_category("Custom", CategoryKind::Expense, "#123456")
        .unwrap();
    insert_built_in(vault, "child", CategoryKind::Expense);
    test.raw()
        .execute(
            "UPDATE category SET parentId = ? WHERE id = 'child'",
            [&category],
        )
        .unwrap();
    vault
        .insert_transactions(&account, None, &[transaction(2, -1160, "h1")])
        .unwrap();
    let id = vault.transactions(&account).unwrap().remove(0).id;
    vault
        .set_transaction_category(&id, Some(&category), Some(CategorySource::Manual))
        .unwrap();
    vault.set_suggested_category(&id, &category).unwrap();
    vault
        .add_rule(&NewRule {
            keyword: "CUSTOMSHOP",
            category_id: &category,
            priority: 100,
            source: RuleSource::User,
        })
        .unwrap();
    vault
        .add_manual_recurring(&NewManualRecurring {
            label: "Membership",
            category_id: Some(&category),
            cadence: Cadence::Monthly,
            amount_cents: -640,
            next_date: date(2026, 9, 1),
        })
        .unwrap();

    vault.delete_category(&category).unwrap();

    let stored = vault.transactions(&account).unwrap().remove(0);
    assert_eq!(stored.category_id, None);
    assert_eq!(stored.category_source, None);
    assert_eq!(stored.suggested_category_id, None);
    assert!(vault.category_rules().unwrap().is_empty());
    assert_eq!(vault.manual_recurring().unwrap()[0].category_id, None);
    let categories = vault.categories().unwrap();
    assert_eq!(categories.len(), 1);
    assert_eq!(categories[0].parent_id, None);
}

#[test]
fn disabling_a_category_clears_suggestions_and_is_reversible() {
    let test = TestVault::new();
    let vault = &test.vault;
    let account = add_giro(vault);
    insert_built_in(vault, "cat-other", CategoryKind::Expense);
    let category = vault
        .add_category("Events", CategoryKind::Expense, "#C2185B")
        .unwrap();
    vault
        .insert_transactions(&account, None, &[transaction(2, -800, "h2")])
        .unwrap();
    let id = vault.transactions(&account).unwrap().remove(0).id;
    vault.set_suggested_category(&id, &category).unwrap();
    let enabled = || {
        let categories = vault.categories().unwrap();
        categories
            .iter()
            .find(|entry| entry.id == category)
            .unwrap()
            .enabled
    };
    assert!(enabled());

    vault
        .disable_category(&category, "cat-other", "cat-income")
        .unwrap();
    let stored = vault.transactions(&account).unwrap().remove(0);
    assert_eq!(stored.suggested_category_id, None);
    assert!(!enabled());

    vault.enable_category(&category).unwrap();
    assert!(enabled());
}

#[test]
fn disabling_a_category_moves_its_transactions_by_sign() {
    let test = TestVault::new();
    let vault = &test.vault;
    let account = add_giro(vault);
    insert_built_in(vault, "cat-other", CategoryKind::Expense);
    insert_built_in(vault, "cat-income", CategoryKind::Income);
    let category = vault
        .add_category("Events", CategoryKind::Expense, "#C2185B")
        .unwrap();
    let transactions = [
        transaction(2, -1160, "debit"),
        transaction(3, 2400, "credit"),
        transaction(4, 0, "zero"),
    ];
    vault
        .insert_transactions(&account, None, &transactions)
        .unwrap();
    for stored in vault.transactions(&account).unwrap() {
        vault
            .set_transaction_category(&stored.id, Some(&category), Some(CategorySource::SeedRule))
            .unwrap();
    }
    assert_eq!(vault.category_transaction_count(&category).unwrap(), 3);

    vault
        .disable_category(&category, "cat-other", "cat-income")
        .unwrap();

    for (dedup_hash, expected) in [
        ("debit", "cat-other"),
        ("credit", "cat-income"),
        ("zero", "cat-other"),
    ] {
        assert_eq!(
            category_of(vault, &account, dedup_hash).as_deref(),
            Some(expected)
        );
    }
    assert_eq!(vault.category_transaction_count(&category).unwrap(), 0);
}

#[test]
fn the_name_and_colour_of_a_category_can_change() {
    let test = TestVault::new();
    insert_built_in(&test.vault, "cat-a", CategoryKind::Transfer);
    test.vault
        .update_category_meta("cat-a", "Umbuchung", Some("#FFFFFF"))
        .unwrap();
    let category = test.vault.categories().unwrap().remove(0);
    assert_eq!(category.name, "Umbuchung");
    assert_eq!(category.color.as_deref(), Some("#FFFFFF"));
    assert!(category.is_system);
}
