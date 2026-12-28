use std::fs;

use rusqlite::Connection;
use vault_store::{StoreError, Vault};

use crate::support::{TestVault, add_giro, raw_connection, transaction, vault_path};

#[test]
fn a_vault_may_move_between_threads() {
    let test = TestVault::new();
    let shared = std::sync::Mutex::new(test.vault);
    std::thread::scope(|scope| {
        scope.spawn(|| shared.lock().unwrap().add_profile("Alice", None).unwrap());
    });
    assert_eq!(shared.lock().unwrap().profiles().unwrap().len(), 1);
}

#[test]
fn creating_makes_parent_folders_and_never_overwrites() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("a/b/v.pvault");
    let vault = Vault::create(&path, "CHF").unwrap();
    assert_eq!(vault.path(), path);
    let meta = vault.meta().unwrap().unwrap();
    assert_eq!(
        (meta.schema_version, meta.base_currency.as_str()),
        (1, "CHF")
    );
    vault.close().unwrap();

    let before = fs::read(&path).unwrap();
    assert!(matches!(
        Vault::create(&path, "EUR"),
        Err(StoreError::AlreadyExists)
    ));
    assert_eq!(fs::read(&path).unwrap(), before);
}

#[test]
fn a_missing_file_is_reported_and_not_created() {
    let folder = tempfile::tempdir().unwrap();
    let path = vault_path(&folder);
    assert!(matches!(Vault::open(&path), Err(StoreError::NotFound)));
    assert!(!path.exists());
}

#[test]
fn a_file_that_is_no_vault_is_refused_unchanged() {
    let folder = tempfile::tempdir().unwrap();
    let database = folder.path().join("other.sqlite");
    Connection::open(&database)
        .unwrap()
        .execute_batch("CREATE TABLE account (id TEXT); INSERT INTO account VALUES ('a');")
        .unwrap();
    let empty = folder.path().join("empty");
    fs::write(&empty, "").unwrap();
    let text = folder.path().join("text");
    fs::write(
        &text,
        "not a database, but long enough to be read. ".repeat(100),
    )
    .unwrap();

    for path in [database, empty, text] {
        let before = fs::read(&path).unwrap();
        assert!(matches!(Vault::open(&path), Err(StoreError::NotAVault)));
        assert_eq!(fs::read(&path).unwrap(), before);
    }
}

#[test]
fn the_file_settings_match_the_kotlin_app() {
    let test = TestVault::new().reopen();
    let raw = raw_connection(test.vault.path());
    let pragma = |name: &str| -> String {
        raw.query_row(
            &format!("SELECT CAST({name} AS TEXT) FROM pragma_{name}"),
            [],
            |row| row.get(0),
        )
        .unwrap()
    };
    assert_eq!(pragma("journal_mode"), "delete");
    assert_eq!(pragma("user_version"), "0");
}

#[test]
fn an_unknown_name_is_a_typed_error() {
    let test = TestVault::new();
    let account = add_giro(&test.vault);
    test.vault
        .insert_transactions(&account, None, &[transaction(2, -1, "a")])
        .unwrap();
    let test = test.reopen_after(
        "UPDATE account SET type = 'CRYPTO'; UPDATE txn SET categorySource = 'ORACLE'",
    );
    assert!(matches!(
        test.vault.accounts(),
        Err(StoreError::UnknownName { column: "type" })
    ));
    let error = test.vault.transactions(&account).unwrap_err();
    assert_eq!(error.to_string(), "unknown name in column categorySource");
}
