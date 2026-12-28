use std::collections::HashSet;

use vault_store::{BatchKind, CategorySource, StoreError, Vault};

use crate::support::{TestVault, add_giro, batch, transaction};

/// What a caller of `in_transaction` may fail with.
#[derive(Debug)]
enum TestError {
    Store,
    Caller,
}

impl From<StoreError> for TestError {
    fn from(_: StoreError) -> Self {
        Self::Store
    }
}

fn names(vault: &Vault) -> Vec<String> {
    let profiles = vault.profiles().unwrap();
    profiles.into_iter().map(|profile| profile.name).collect()
}

#[test]
fn a_repeated_import_adds_only_new_transactions() {
    let test = TestVault::new();
    let vault = &test.vault;
    let account = add_giro(vault);
    let import = vault
        .create_batch(&account, &batch(BatchKind::Transactions, 3_184_207))
        .unwrap();
    let insert = |transactions: &[_]| {
        vault
            .insert_transactions(&account, Some(&import), transactions)
            .unwrap()
    };
    let first = transaction(6, -3145, "a");
    assert_eq!(insert(&[first.clone(), transaction(7, -2199, "b")]), 2);
    assert_eq!(insert(&[first, transaction(8, -640, "c")]), 1);

    assert_eq!(vault.transaction_count(&account).unwrap(), 3);
    assert_eq!(vault.batches(&account).unwrap().len(), 1);
    assert_eq!(
        vault.current_balance_cents(&account).unwrap(),
        Some(3_184_207)
    );
    assert_eq!(vault.net_flow_cents(&account).unwrap(), -5984);
    let stored = vault.transactions(&account).unwrap();
    let hashes: Vec<&str> = stored.iter().map(|row| row.dedup_hash.as_str()).collect();
    assert_eq!(hashes, ["c", "b", "a"], "newest first");
    assert_eq!(stored[0].import_batch_id.as_deref(), Some(import.as_str()));
}

#[test]
fn deleting_a_batch_reverts_the_import() {
    let test = TestVault::new();
    let vault = &test.vault;
    let account = add_giro(vault);
    let import = vault
        .create_batch(&account, &batch(BatchKind::Transactions, 0))
        .unwrap();
    let transactions = [transaction(6, -3145, "a"), transaction(7, -2199, "b")];
    vault
        .insert_transactions(&account, Some(&import), &transactions)
        .unwrap();
    assert_eq!(
        vault.existing_dedup_hashes(&account).unwrap(),
        HashSet::from(["a".to_owned(), "b".to_owned()])
    );

    vault.delete_batch(&import).unwrap();
    assert_eq!(vault.transaction_count(&account).unwrap(), 0);
    assert_eq!(vault.batch(&import).unwrap(), None);
    assert!(vault.existing_dedup_hashes(&account).unwrap().is_empty());
}

#[test]
fn categories_and_suggestions_can_be_set_and_cleared() {
    let test = TestVault::new();
    let vault = &test.vault;
    let account = add_giro(vault);
    vault
        .insert_transactions(&account, None, &[transaction(2, -1160, "a")])
        .unwrap();
    let id = vault.transactions(&account).unwrap().remove(0).id;
    assert_eq!(vault.uncategorized_count(&account).unwrap(), 1);

    vault
        .set_transaction_category(&id, Some("cat-a"), Some(CategorySource::UserRule))
        .unwrap();
    vault.set_suggested_category(&id, "cat-b").unwrap();
    let stored = vault.transactions(&account).unwrap().remove(0);
    assert_eq!(stored.category_id.as_deref(), Some("cat-a"));
    assert_eq!(stored.category_source, Some(CategorySource::UserRule));
    assert_eq!(stored.suggested_category_id.as_deref(), Some("cat-b"));
    assert_eq!(vault.uncategorized_count(&account).unwrap(), 0);

    vault.set_transaction_category(&id, None, None).unwrap();
    vault.clear_suggestion(&id).unwrap();
    let stored = vault.transactions(&account).unwrap().remove(0);
    assert_eq!((stored.category_id, stored.category_source), (None, None));
    assert_eq!(stored.suggested_category_id, None);
}

#[test]
fn a_failing_body_rolls_every_write_back() {
    let test = TestVault::new();
    let vault = &test.vault;
    let account = add_giro(vault);
    let result: Result<(), TestError> = vault.in_transaction(|| {
        // Opens a transaction of its own.
        vault.insert_transactions(&account, None, &[transaction(2, -1160, "a")])?;
        vault.add_profile("Alice", None)?;
        Err(TestError::Caller)
    });
    assert!(matches!(result, Err(TestError::Caller)));
    assert_eq!(vault.transaction_count(&account).unwrap(), 0);
    assert!(names(vault).is_empty());

    // The vault stays usable.
    vault.add_profile("Bob", None).unwrap();
    assert_eq!(names(&test.reopen().vault), ["Bob"]);
}

#[test]
fn a_failing_inner_transaction_takes_back_only_its_own_writes() {
    let test = TestVault::new();
    let vault = &test.vault;
    let result: Result<(), TestError> = vault.in_transaction(|| {
        vault.add_profile("Alice", None)?;
        let inner: Result<(), TestError> = vault.in_transaction(|| {
            vault.add_profile("Bob", None)?;
            Err(TestError::Caller)
        });
        assert!(inner.is_err());
        vault.add_profile("Carol", None)?;
        Ok(())
    });
    assert!(result.is_ok());
    assert_eq!(names(&test.reopen().vault), ["Alice", "Carol"]);
}

#[test]
fn a_panicking_body_rolls_back() {
    let test = TestVault::new();
    let vault = &test.vault;
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        vault.in_transaction(|| -> Result<(), StoreError> {
            vault.add_profile("Alice", None)?;
            panic!("expected by the test")
        })
    }));
    assert!(outcome.is_err());
    assert!(names(vault).is_empty());
    vault.add_profile("Bob", None).unwrap();
    assert_eq!(names(vault), ["Bob"]);
}
