use std::fs;

use jiff::civil::date;
use rusqlite::Connection;
use vault_store::{BatchKind, Cadence, NewManualRecurring, StoreError, Vault};

use crate::support::{TestVault, add_giro, batch, raw_connection, transaction, vault_path};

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
fn the_file_settings_stay_as_older_app_versions_expect() {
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
fn an_unknown_name_is_an_error_only_where_it_decides_something() {
    let test = TestVault::new();
    let account = add_giro(&test.vault);
    test.vault
        .insert_transactions(&account, None, &[transaction(2, -1, "a")])
        .unwrap();
    test.vault
        .create_batch(&account, &batch(BatchKind::Transactions, 0))
        .unwrap();
    test.vault
        .add_manual_recurring(&NewManualRecurring {
            label: "Rent",
            category_id: None,
            cadence: Cadence::Yearly,
            amount_cents: -1,
            next_date: date(2026, 8, 7),
        })
        .unwrap();
    let test = test.reopen_after(
        "UPDATE account SET type = 'CRYPTO'; UPDATE txn SET categorySource = 'ORACLE';
         UPDATE importBatch SET kind = 'API'; UPDATE recurringManual SET cadence = 'WEEKLY'",
    );
    let error = test.vault.accounts().unwrap_err();
    assert!(matches!(error, StoreError::UnknownName { column: "type" }));
    assert_eq!(error.to_string(), "unknown name in column type");

    let transactions = test.vault.transactions(&account).unwrap();
    assert_eq!(transactions[0].category_source, None);
    assert_eq!(test.vault.batches(&account).unwrap()[0].kind, None);
    let series = test.vault.manual_recurring().unwrap();
    assert_eq!(series[0].cadence, Cadence::Monthly);
}
