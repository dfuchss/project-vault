//! Reads a vault of an older app version (synthetic data, exported once as SQL and fixed since) and
//! compares its schema with a new one.

use std::{
    collections::{BTreeSet, HashSet},
    fs,
    path::Path,
};

use jiff::civil::{Date, date};
use rusqlite::{Connection, types::Value};
use vault_protocol::{AccountType, CategoryKind};
use vault_store::{
    Account, BatchKind, Cadence, Category, CategorySource, Holding, ImportBatch, ManualRecurring,
    RuleSource, Transaction, Vault,
};

use crate::support::{TestVault, raw_connection, rows, vault_path};

const JULY_31: Date = date(2026, 7, 31);
const AUGUST_7: Date = date(2026, 8, 7);
const AUGUST_9: Date = date(2026, 8, 9);

/// The value of an optional text column.
#[allow(clippy::unnecessary_wraps)]
fn text(value: &str) -> Option<String> {
    Some(value.to_owned())
}

/// Builds the file from the SQL dump.
fn write_reference_vault(path: &Path) {
    let dump =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/vault/reference-vault.sql");
    let sql = fs::read_to_string(dump).unwrap();
    raw_connection(path).execute_batch(&sql).unwrap();
}

#[test]
fn every_row_of_the_reference_vault_is_read() {
    let folder = tempfile::tempdir().unwrap();
    let path = vault_path(&folder);
    write_reference_vault(&path);
    let before = fs::read(&path).unwrap();
    let vault = Vault::open(&path).unwrap();
    assert_reference_vault(&vault);
    vault.close().unwrap();
    assert_eq!(
        fs::read(&path).unwrap(),
        before,
        "opening a clean vault writes nothing"
    );
}

/// Compares every table with what the reference vault holds.
fn assert_reference_vault(vault: &Vault) {
    let meta = vault.meta().unwrap().unwrap();
    assert_eq!(
        (meta.schema_version, meta.app_version.as_str()),
        (1, "0.1.0")
    );
    assert_eq!((meta.created_at, meta.modified_at), (1_000, 1_000));
    assert_eq!(meta.base_currency, "EUR");
    assert_profiles(vault);
    assert_accounts(vault);
    assert_categories(vault);
    assert_rules_and_settings(vault);
    assert_batches(vault);
    assert_transactions(vault);
    assert_holdings(vault);
    assert_recurring(vault);
}

fn assert_profiles(vault: &Vault) {
    let profiles: Vec<_> = vault
        .profiles()
        .unwrap()
        .into_iter()
        .map(|profile| (profile.id, profile.name, profile.color, profile.created_at))
        .collect();
    let expected = [
        ("profile-b", "Bob", None, 1_002),
        ("profile-c", "Bob", text("#4C8BF5"), 1_003),
        ("profile-a", "Älice", text("#E45858"), 1_001),
    ]
    .map(|(id, name, color, created_at)| (id.to_owned(), name.to_owned(), color, created_at));
    assert_eq!(profiles, expected);

    let owners = |account: &str| -> Vec<(String, f64)> {
        let owners = vault.account_owners(account).unwrap();
        owners
            .into_iter()
            .map(|owner| (owner.profile_id, owner.share))
            .collect()
    };
    assert_eq!(
        owners("account-giro"),
        [
            ("profile-a".to_owned(), 1.0 / 3.0),
            ("profile-b".to_owned(), 0.5)
        ]
    );
    assert_eq!(owners("account-depot"), [("profile-a".to_owned(), 1.0)]);
    assert!(owners("account-karte").is_empty());
}

fn assert_accounts(vault: &Vault) {
    let account = |id: &str, name: &str, account_type, created_at| Account {
        id: id.to_owned(),
        name: name.to_owned(),
        account_type,
        currency: "EUR".to_owned(),
        institution: None,
        iban: None,
        opening_balance_cents: 0,
        opening_date: None,
        created_at,
        live_quotes: false,
    };
    let expected = [
        Account {
            institution: text("ING"),
            live_quotes: true,
            ..account("account-depot", "Depot", AccountType::Depot, 1_011)
        },
        Account {
            institution: text("DKB"),
            iban: text("DE00 0000"),
            opening_balance_cents: 12_345,
            opening_date: Some(date(1969, 12, 31)),
            ..account(
                "account-giro",
                "Gemeinschaftskonto",
                AccountType::Giro,
                1_010,
            )
        },
        Account {
            currency: "USD".to_owned(),
            ..account("account-karte", "Karte", AccountType::Kreditkarte, 1_013)
        },
        account("account-tagesgeld", "Sparen", AccountType::Tagesgeld, 1_012),
    ];
    assert_eq!(vault.accounts().unwrap(), expected);
}

fn assert_categories(vault: &Vault) {
    let category = |id: &str, name: &str, kind| Category {
        id: id.to_owned(),
        parent_id: None,
        name: name.to_owned(),
        kind,
        icon: None,
        color: None,
        is_system: true,
        enabled: true,
    };
    let expected = [
        Category {
            icon: text("coin"),
            ..category("cat-income", "Einkünfte", CategoryKind::Income)
        },
        Category {
            parent_id: text("cat-other"),
            color: text("#C2185B"),
            is_system: false,
            enabled: false,
            ..category("cat-events", "Events", CategoryKind::Expense)
        },
        Category {
            color: text("#9AA6AD"),
            ..category("cat-other", "Sonstiges", CategoryKind::Expense)
        },
        category("cat-transfer", "Umbuchung", CategoryKind::Transfer),
    ];
    assert_eq!(vault.categories().unwrap(), expected);
}

fn assert_rules_and_settings(vault: &Vault) {
    let rules: Vec<_> = vault
        .category_rules()
        .unwrap()
        .into_iter()
        .map(|rule| {
            (
                rule.id,
                rule.keyword,
                rule.category_id,
                rule.priority,
                rule.source,
                rule.created_at,
            )
        })
        .collect();
    let expected = [
        ("rule-2", "KINO", "cat-events", 100, RuleSource::User, 1_021),
        ("rule-1", "REWE", "cat-other", 0, RuleSource::Seed, 1_020),
        ("rule-3", "ALDI", "cat-other", 0, RuleSource::Seed, 1_022),
    ]
    .map(|(id, keyword, category, priority, source, created_at)| {
        (
            id.to_owned(),
            keyword.to_owned(),
            category.to_owned(),
            priority,
            source,
            created_at,
        )
    });
    assert_eq!(rules, expected);
    assert_eq!(
        vault.suppressed_rules().unwrap(),
        HashSet::from([("MÜLLER".to_owned(), "cat-gone".to_owned())])
    );
    let settings: Vec<_> = vault.settings().unwrap().into_iter().collect();
    assert_eq!(
        settings,
        [
            ("classification.embedding.threshold", "0.51"),
            ("empty", "")
        ]
        .map(|(key, value)| (key.to_owned(), value.to_owned()))
    );
}

fn assert_batches(vault: &Vault) {
    let batch = |id: &str, account: &str, kind, source: &str, imported_at| ImportBatch {
        id: id.to_owned(),
        account_id: account.to_owned(),
        kind: Some(kind),
        source_name: source.to_owned(),
        institution: None,
        statement_number: None,
        period_start: None,
        period_end: None,
        valuation_date: None,
        end_balance_cents: None,
        reconciled: true,
        imported_at,
        item_count: 1,
    };
    let giro = ImportBatch {
        institution: text("DKB"),
        statement_number: text("8/2026"),
        period_start: Some(JULY_31),
        period_end: Some(AUGUST_7),
        end_balance_cents: Some(3_184_207),
        item_count: 3,
        ..batch(
            "batch-giro",
            "account-giro",
            BatchKind::Transactions,
            "august.pdf",
            1_030,
        )
    };
    let live = ImportBatch {
        valuation_date: Some(AUGUST_9),
        reconciled: false,
        ..batch(
            "batch-live",
            "account-depot",
            BatchKind::Live,
            "Börse",
            1_032,
        )
    };
    let depot = ImportBatch {
        institution: text("ING"),
        valuation_date: Some(JULY_31),
        end_balance_cents: Some(126_000),
        item_count: 2,
        ..batch(
            "batch-depot",
            "account-depot",
            BatchKind::Depot,
            "depot.csv",
            1_031,
        )
    };
    assert_eq!(vault.batch("batch-giro").unwrap().as_ref(), Some(&giro));
    assert_eq!(vault.batches("account-giro").unwrap(), [giro]);
    assert_eq!(vault.batches("account-depot").unwrap(), [live, depot]);
}

fn assert_transactions(vault: &Vault) {
    let transaction = |number: i64, booking_date, amount_cents, purpose: &str| Transaction {
        id: format!("txn-{number}"),
        account_id: "account-giro".to_owned(),
        booking_date,
        value_date: None,
        amount_cents,
        currency: "EUR".to_owned(),
        counterparty: None,
        purpose: purpose.to_owned(),
        booking_type: None,
        category_id: None,
        category_source: None,
        suggested_category_id: None,
        import_batch_id: None,
        dedup_hash: format!("hash-{number}"),
        created_at: 1_039 + number,
    };
    let giro = [
        Transaction {
            suggested_category_id: text("cat-events"),
            ..transaction(2, AUGUST_9, 0, "-- no comment")
        },
        Transaction {
            category_id: text("cat-income"),
            category_source: Some(CategorySource::SeedRule),
            import_batch_id: text("batch-giro"),
            ..transaction(3, AUGUST_9, 250_000, "")
        },
        Transaction {
            value_date: Some(date(2026, 8, 6)),
            counterparty: text("O'Brien \"Pub\""),
            booking_type: text("Kartenzahlung"),
            category_id: text("cat-other"),
            category_source: Some(CategorySource::Manual),
            import_batch_id: text("batch-giro"),
            ..transaction(1, AUGUST_7, -3_145, "Zeile 1\nZeile 2; ß€😀")
        },
    ];
    let card = Transaction {
        account_id: "account-karte".to_owned(),
        currency: "USD".to_owned(),
        category_id: text("cat-other"),
        category_source: Some(CategorySource::UserRule),
        dedup_hash: "hash-1".to_owned(),
        ..transaction(4, date(1969, 12, 31), i64::MIN, "Limit")
    };
    assert_eq!(vault.transactions("account-giro").unwrap(), giro);
    assert_eq!(vault.transactions("account-karte").unwrap(), [card]);
}

fn assert_holdings(vault: &Vault) {
    let depot = "account-depot";
    let holding = |number: u8, name: &str, quantity: &str, market_value_cents| Holding {
        id: format!("holding-{number}"),
        account_id: depot.to_owned(),
        import_batch_id: text("batch-depot"),
        isin: None,
        wkn: None,
        name: name.to_owned(),
        quantity: quantity.to_owned(),
        price_text: None,
        market_value_cents,
        currency: "EUR".to_owned(),
        valuation_date: Some(JULY_31),
        quote_at: None,
    };
    let statement = [
        Holding {
            isin: text("DE0000000001"),
            wkn: text("000001"),
            price_text: text("109,2466 EUR"),
            ..holding(1, "ACME", "2.50000", 63_000)
        },
        holding(2, "ETF", "10", 63_000),
    ];
    let live = Holding {
        import_batch_id: text("batch-live"),
        isin: text("DE0000000001"),
        price_text: text("260.00"),
        valuation_date: Some(AUGUST_9),
        quote_at: Some(1_786_132_583_000),
        ..holding(3, "ACME", "2.50000", 65_000)
    };
    assert_eq!(
        vault.holdings_for_valuation_date(depot, JULY_31).unwrap(),
        statement
    );
    assert_eq!(vault.latest_holdings(depot).unwrap(), [live]);
    assert_eq!(vault.valuation_dates(depot).unwrap(), [AUGUST_9, JULY_31]);
    assert_eq!(vault.statement_valuation_dates(depot).unwrap(), [JULY_31]);
    assert_eq!(
        vault.live_valuation_dates(depot).unwrap(),
        BTreeSet::from([AUGUST_9])
    );
}

fn assert_recurring(vault: &Vault) {
    let overrides: Vec<_> = vault
        .recurring_overrides()
        .unwrap()
        .into_values()
        .map(|entry| (entry.merchant_key, entry.label, entry.hidden))
        .collect();
    assert_eq!(
        overrides,
        [
            ("KARTE".to_owned(), None, true),
            ("SATURN".to_owned(), text("Apple Care"), false)
        ]
    );
    let series = |id: &str, label: &str, cadence, amount_cents, next_date| ManualRecurring {
        id: id.to_owned(),
        label: label.to_owned(),
        category_id: None,
        cadence,
        amount_cents,
        next_date,
    };
    let expected = [
        series("manual-2", "Gym", Cadence::Monthly, -3_490, AUGUST_7),
        ManualRecurring {
            category_id: text("cat-other"),
            ..series(
                "manual-1",
                "Versicherung",
                Cadence::Yearly,
                -12_900,
                AUGUST_9,
            )
        },
        ManualRecurring {
            category_id: text("cat-income"),
            ..series("manual-3", "Bonus", Cadence::Quarterly, 5_000, JULY_31)
        },
    ];
    assert_eq!(vault.manual_recurring().unwrap(), expected);
}

/// What SQLite makes of the schema: columns, indexes and foreign keys of every table.
fn schema(connection: &Connection) -> Vec<(String, Vec<Vec<Value>>)> {
    let queries = [
        "SELECT t.name, c.* FROM sqlite_master t, pragma_table_xinfo(t.name) c
         WHERE t.type = 'table' ORDER BY t.name, c.cid",
        "SELECT t.name, i.name, i.\"unique\", i.origin, i.partial, c.*
         FROM sqlite_master t, pragma_index_list(t.name) i, pragma_index_xinfo(i.name) c
         WHERE t.type = 'table' ORDER BY t.name, i.name, c.seqno",
        "SELECT t.name, f.* FROM sqlite_master t, pragma_foreign_key_list(t.name) f
         WHERE t.type = 'table' ORDER BY t.name, f.id, f.seq",
        "SELECT type, name, tbl_name FROM sqlite_master ORDER BY type, name",
        "SELECT name, wr, strict FROM pragma_table_list WHERE schema = 'main' ORDER BY name",
    ];
    queries
        .map(|query| (query.to_owned(), rows(connection, query)))
        .into()
}

#[test]
fn a_new_vault_has_the_schema_of_the_reference_vault() {
    let folder = tempfile::tempdir().unwrap();
    let path = vault_path(&folder);
    write_reference_vault(&path);
    let expected = schema(&raw_connection(&path));
    assert!(expected.iter().all(|(_, rows)| !rows.is_empty()));
    assert_eq!(schema(&TestVault::new().raw()), expected);
}
