use vault_protocol::AccountType;
use vault_store::{BatchKind, NewAccount, StoreError};

use crate::support::{TestVault, add_giro, batch, count, transaction};

#[test]
fn a_joint_account_has_several_owners() {
    let test = TestVault::new();
    let vault = &test.vault;
    let alice = vault.add_profile("Alice", Some("#E45858")).unwrap();
    let bob = vault.add_profile("Bob", None).unwrap();
    let account = vault
        .add_account(&NewAccount {
            owner_profile_ids: &[&bob, &alice],
            institution: Some("DKB"),
            iban: Some("DE00 0000"),
            ..NewAccount::new("Gemeinschaftskonto", AccountType::Giro)
        })
        .unwrap();

    let names = |account: &str| -> Vec<String> {
        let owners = vault.profiles_for_account(account).unwrap();
        owners.into_iter().map(|owner| owner.name).collect()
    };
    assert_eq!(names(&account), ["Alice", "Bob"]);
    let shares: Vec<f64> = vault
        .account_owners(&account)
        .unwrap()
        .iter()
        .map(|owner| owner.share)
        .collect();
    assert_eq!(shares, [0.5, 0.5]);
    let owned = vault.accounts_for_profile(&alice).unwrap();
    assert_eq!(owned, vault.accounts().unwrap());
    assert_eq!(owned[0].institution.as_deref(), Some("DKB"));

    vault.set_account_owners(&account, &[&alice]).unwrap();
    assert_eq!(names(&account), ["Alice"]);
    vault.set_account_owners(&account, &[]).unwrap();
    assert!(names(&account).is_empty());
}

#[test]
fn an_unknown_owner_is_refused_and_leaves_no_account() {
    let test = TestVault::new().reopen();
    let result = test.vault.add_account(&NewAccount {
        owner_profile_ids: &["nobody"],
        ..NewAccount::new("Giro", AccountType::Giro)
    });
    assert!(matches!(result, Err(StoreError::Database(_))));
    assert!(test.vault.accounts().unwrap().is_empty());
}

#[test]
fn a_deleted_profile_leaves_its_accounts() {
    let test = TestVault::new();
    let vault = &test.vault;
    let alice = vault.add_profile("Alice", None).unwrap();
    let account = add_giro(vault);
    vault.set_account_owners(&account, &[&alice]).unwrap();

    vault
        .update_profile(&alice, "Alicia", Some("#111111"))
        .unwrap();
    let profile = vault.profiles().unwrap().remove(0);
    assert_eq!(
        (profile.name.as_str(), profile.color.as_deref()),
        ("Alicia", Some("#111111"))
    );

    vault.delete_profile(&alice).unwrap();
    assert!(vault.profiles().unwrap().is_empty());
    assert!(vault.account_owners(&account).unwrap().is_empty());
    assert!(vault.account(&account).unwrap().is_some());
}

#[test]
fn deleting_an_account_removes_everything_under_it() {
    let test = TestVault::new();
    let vault = &test.vault;
    let alice = vault.add_profile("Alice", None).unwrap();
    let account = add_giro(vault);
    vault.set_account_owners(&account, &[&alice]).unwrap();
    let import = vault
        .create_batch(&account, &batch(BatchKind::Transactions, 0))
        .unwrap();
    let transactions = [transaction(2, -1160, "a"), transaction(3, -2340, "b")];
    vault
        .insert_transactions(&account, Some(&import), &transactions)
        .unwrap();
    let other = add_giro(vault);
    vault
        .insert_transactions(&other, None, &[transaction(4, -640, "c")])
        .unwrap();

    vault.delete_account(&account).unwrap();

    assert_eq!(vault.account(&account).unwrap(), None);
    let raw = test.raw();
    for (table, expected) in [
        ("account", 1),
        ("txn", 1),
        ("importBatch", 0),
        ("accountOwner", 0),
        ("profile", 1),
    ] {
        assert_eq!(count(&raw, table), expected, "{table}");
    }
    assert_eq!(vault.transaction_count(&other).unwrap(), 1);
}

#[test]
fn the_balance_is_unknown_before_the_first_import() {
    let test = TestVault::new();
    let account = add_giro(&test.vault);
    assert_eq!(test.vault.current_balance_cents(&account).unwrap(), None);
    assert_eq!(test.vault.net_flow_cents(&account).unwrap(), 0);
}

#[test]
fn live_quotes_are_opt_in_and_persist() {
    let test = TestVault::new();
    let account = add_giro(&test.vault);
    let enabled = |test: &TestVault| test.vault.account(&account).unwrap().unwrap().live_quotes;
    assert!(!enabled(&test));
    test.vault.set_live_quotes_enabled(&account, true).unwrap();
    let test = test.reopen();
    assert!(enabled(&test));
    test.vault.set_live_quotes_enabled(&account, false).unwrap();
    assert!(!enabled(&test));
}
