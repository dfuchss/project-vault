use jiff::civil::date;
use vault_store::{BatchKind, NewHolding, Vault};

use crate::support::{TestVault, add_depot, add_giro, batch, count, holding, rows, transaction};

/// Takes away everything later app versions added.
const FIRST_VERSION: &str = "
    DROP TABLE recurringOverride;
    DROP TABLE recurringManual;
    DROP TABLE vaultSetting;
    DROP TABLE ruleSuppression;
    ALTER TABLE category DROP COLUMN enabled;
    ALTER TABLE account DROP COLUMN liveQuotes;
    ALTER TABLE holding DROP COLUMN quoteAt;
";

#[test]
fn a_vault_of_the_first_version_gains_tables_and_columns() {
    let test = TestVault::new();
    let account = add_giro(&test.vault);
    let depot = add_depot(&test.vault);
    test.raw()
        .execute(
            "INSERT INTO category(id, name, kind) VALUES ('cat-a', 'A', 'EXPENSE')",
            [],
        )
        .unwrap();
    let test = test.reopen_after(FIRST_VERSION);
    let vault = &test.vault;

    assert!(vault.categories().unwrap()[0].enabled);
    assert!(!vault.account(&account).unwrap().unwrap().live_quotes);
    assert!(vault.recurring_overrides().unwrap().is_empty());
    assert!(vault.manual_recurring().unwrap().is_empty());
    vault.set_setting("k", "v").unwrap();
    vault.suppress_rule("LIDL", "cat-a").unwrap();
    let quoted = NewHolding {
        quote_at: Some(1),
        ..holding("ACME", "10", 1)
    };
    vault
        .store_depot_snapshot(&depot, Some(date(2026, 8, 9)), None, &[quoted])
        .unwrap();
    assert_eq!(vault.latest_holdings(&depot).unwrap()[0].quote_at, Some(1));
}

#[test]
fn rows_of_a_vanished_account_or_profile_are_purged() {
    let test = TestVault::new();
    let vault = &test.vault;
    let (alice, bob) = (
        vault.add_profile("Alice", None).unwrap(),
        vault.add_profile("Bob", None).unwrap(),
    );
    let (kept, gone) = (add_giro(vault), add_giro(vault));
    for account in [&kept, &gone] {
        let import = vault
            .create_batch(account, &batch(BatchKind::Transactions, 0))
            .unwrap();
        vault.set_account_owners(account, &[&alice, &bob]).unwrap();
        vault
            .insert_transactions(account, Some(&import), &[transaction(2, -1, "a")])
            .unwrap();
        vault
            .store_depot_snapshot(account, None, None, &[holding("ACME", "1", 1)])
            .unwrap();
    }
    let test = test.reopen_after(&format!(
        "DELETE FROM account WHERE id = '{gone}'; DELETE FROM profile WHERE id = '{bob}'"
    ));

    let raw = test.raw();
    for table in ["txn", "holding", "importBatch", "accountOwner"] {
        assert_eq!(count(&raw, table), 1, "{table}");
    }
    assert_eq!(
        test.vault.account_owners(&kept).unwrap()[0].profile_id,
        alice
    );
}

/// One dangling reference in every column that can hold one without a declared account or
/// profile, plus a category whose parent vanished.
const DANGLING_REFERENCES: &str = "
    INSERT INTO category(id, parentId, name, kind) VALUES ('child', 'gone', 'Child', 'EXPENSE');
    UPDATE txn SET categoryId = 'gone', categorySource = 'MANUAL', suggestedCategoryId = 'gone',
        importBatchId = 'gone';
    UPDATE holding SET importBatchId = 'gone';
    INSERT INTO categoryRule VALUES ('rule', 'REWE', 'gone', 0, 'SEED', 0);
    INSERT INTO ruleSuppression VALUES ('REWE', 'gone', 0);
    INSERT INTO recurringManual VALUES ('manual', 'Gym', 'gone', 'MONTHLY', -1, 0, 0);
";

fn vault_with_dangling_references() -> (TestVault, String) {
    let test = TestVault::new();
    let account = add_giro(&test.vault);
    let transactions = [transaction(2, -1, "a"), transaction(3, 5, "b")];
    test.vault
        .insert_transactions(&account, None, &transactions)
        .unwrap();
    test.vault
        .store_depot_snapshot(
            &account,
            Some(date(2026, 7, 31)),
            None,
            &[holding("ACME", "1", 1)],
        )
        .unwrap();
    (test.reopen_after(DANGLING_REFERENCES), account)
}

fn assert_no_violations(vault: &Vault) {
    let raw = crate::support::raw_connection(vault.path());
    assert!(rows(&raw, "PRAGMA foreign_key_check").is_empty());
}

#[test]
fn dangling_references_lose_no_data() {
    let (test, account) = vault_with_dangling_references();
    let vault = &test.vault;
    assert_no_violations(vault);
    assert_eq!(vault.categories().unwrap()[0].parent_id, None);

    let stored = vault.transactions(&account).unwrap();
    assert_eq!(stored.len(), 2);
    assert_eq!(stored[0].category_id.as_deref(), Some("gone"));
    assert_eq!(stored[0].suggested_category_id.as_deref(), Some("gone"));
    assert_eq!(stored[0].import_batch_id.as_deref(), Some("gone"));
    assert_eq!(vault.category_rules().unwrap().len(), 1);
    assert_eq!(vault.suppressed_rules().unwrap().len(), 1);
    assert_eq!(vault.manual_recurring().unwrap().len(), 1);
    assert_eq!(
        vault.statement_valuation_dates(&account).unwrap(),
        [date(2026, 7, 31)]
    );
}

#[test]
fn dangling_references_do_not_break_later_changes() {
    let (test, account) = vault_with_dangling_references();
    let vault = &test.vault;
    let id = vault.transactions(&account).unwrap().remove(0).id;
    vault.set_suggested_category(&id, "also-gone").unwrap();
    vault.clear_suggestion(&id).unwrap();
    vault.set_transaction_category(&id, None, None).unwrap();
    vault.update_category_meta("child", "Kind", None).unwrap();
    vault.disable_category("child", "gone", "gone").unwrap();
    assert_eq!(vault.category_transaction_count("gone").unwrap(), 1);
    vault.delete_category("gone").unwrap();
    assert_eq!(vault.uncategorized_count(&account).unwrap(), 2);
    vault.delete_category("child").unwrap();
    vault.delete_batch("gone").unwrap();
    assert_eq!(vault.transaction_count(&account).unwrap(), 0);
    vault.delete_account(&account).unwrap();
    assert_no_violations(vault);
}
