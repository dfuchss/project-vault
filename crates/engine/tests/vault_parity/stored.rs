//! What the store reads from a vault, in the form of `storedData` in `VaultParityTest.kt`.

use jiff::civil::Date;
use serde_json::{Value, json};
use vault_import::is_supported;
use vault_protocol::{AccountType, Bank, StatementKind};
use vault_store::{Account, Holding, ImportBatch, Transaction, Vault};

use crate::Sections;

pub(crate) fn read(vault: &Vault) -> Sections {
    let accounts = vault.accounts().unwrap();
    let of_accounts = |read: &dyn Fn(&str) -> Vec<Value>| -> Value {
        accounts
            .iter()
            .flat_map(|account| read(&account.id))
            .collect()
    };
    let mut sections = Sections::new();
    let mut add = |name: &str, items: Value| sections.insert(name.to_owned(), items);
    add(
        "accounts and balances",
        accounts
            .iter()
            .map(|account| account_item(vault, account))
            .collect(),
    );
    add(
        "transactions",
        of_accounts(&|id| all(&vault.transactions(id).unwrap(), transaction_item)),
    );
    add(
        "latest holdings",
        of_accounts(&|id| all(&vault.latest_holdings(id).unwrap(), holding_item)),
    );
    add(
        "holdings per snapshot",
        of_accounts(&|id| snapshots(vault, id)),
    );
    add("snapshots", of_accounts(&|id| snapshot_dates(vault, id)));
    add(
        "import batches",
        of_accounts(&|id| all(&vault.batches(id).unwrap(), batch_item)),
    );
    sections.append(&mut read_catalog(vault));
    sections.append(&mut read_choices(vault));
    sections
}

fn all<T>(rows: &[T], item: impl FnMut(&T) -> Value) -> Vec<Value> {
    rows.iter().map(item).collect()
}

fn text(date: Option<Date>) -> Option<String> {
    date.map(|date| date.to_string())
}

fn account_item(vault: &Vault, account: &Account) -> Value {
    let id = &account.id;
    let owners = vault.profiles_for_account(id).unwrap().into_iter();
    let kind = match account.account_type {
        AccountType::Giro | AccountType::Tagesgeld => StatementKind::Giro,
        AccountType::Kreditkarte => StatementKind::CreditCard,
        AccountType::Depot => StatementKind::Depot,
    };
    let bank = Bank::from_institution(account.institution.as_deref());
    json!({
        "id": id,
        "name": account.name,
        "type": account.account_type.name(),
        "currency": account.currency,
        "institution": account.institution,
        "iban": account.iban,
        "liveQuotes": account.live_quotes,
        "balance": vault.current_balance_cents(id).unwrap(),
        "netFlow": vault.net_flow_cents(id).unwrap(),
        "transactions": vault.transaction_count(id).unwrap(),
        "uncategorized": vault.uncategorized_count(id).unwrap(),
        "owners": owners.map(|profile| profile.id).collect::<Vec<_>>(),
        "canImport": bank.is_none_or(|bank| is_supported(bank, kind)),
    })
}

fn transaction_item(row: &Transaction) -> Value {
    json!({
        "id": row.id,
        "account": row.account_id,
        "bookingDate": row.booking_date.to_string(),
        "valueDate": text(row.value_date),
        "amount": row.amount_cents,
        "currency": row.currency,
        "counterparty": row.counterparty,
        "purpose": row.purpose,
        "bookingType": row.booking_type,
        "category": row.category_id,
        "source": row.category_source.map(vault_store::CategorySource::name),
        "suggestion": row.suggested_category_id,
        "batch": row.import_batch_id,
        "hash": row.dedup_hash,
        "createdAt": row.created_at,
    })
}

fn holding_item(holding: &Holding) -> Value {
    json!({
        "id": holding.id,
        "account": holding.account_id,
        "batch": holding.import_batch_id,
        "isin": holding.isin,
        "wkn": holding.wkn,
        "name": holding.name,
        "quantity": holding.quantity,
        "price": holding.price_text,
        "value": holding.market_value_cents,
        "currency": holding.currency,
        "date": text(holding.valuation_date),
        "quoteAt": holding.quote_at,
    })
}

fn snapshots(vault: &Vault, account: &str) -> Vec<Value> {
    let dates = vault.valuation_dates(account).unwrap().into_iter();
    let holdings = dates.flat_map(|date| vault.holdings_for_valuation_date(account, date).unwrap());
    holdings.map(|holding| holding_item(&holding)).collect()
}

fn snapshot_dates(vault: &Vault, account: &str) -> Vec<Value> {
    let live = vault.live_valuation_dates(account).unwrap();
    let statements = vault.statement_valuation_dates(account).unwrap();
    all(&vault.valuation_dates(account).unwrap(), |date| {
        json!({
            "account": account,
            "date": date.to_string(),
            "isLive": live.contains(date),
            "isStatement": statements.contains(date),
        })
    })
}

fn batch_item(batch: &ImportBatch) -> Value {
    json!({
        "id": batch.id,
        "account": batch.account_id,
        "kind": batch.kind.map(vault_store::BatchKind::name),
        "sourceName": batch.source_name,
        "institution": batch.institution,
        "statementNumber": batch.statement_number,
        "periodStart": text(batch.period_start),
        "periodEnd": text(batch.period_end),
        "valuationDate": text(batch.valuation_date),
        "endBalance": batch.end_balance_cents,
        "reconciled": batch.reconciled,
        "importedAt": batch.imported_at,
        "itemCount": batch.item_count,
    })
}

/// The categories and rules, as the seeding left them.
fn read_catalog(vault: &Vault) -> Sections {
    let categories = all(&vault.categories().unwrap(), |category| {
        json!({
            "id": category.id,
            "name": category.name,
            "kind": category.kind.name(),
            "color": category.color,
            "isSystem": category.is_system,
            "enabled": category.enabled,
        })
    });
    let rules = all(&vault.category_rules().unwrap(), |rule| {
        json!({
            "keyword": rule.keyword,
            "category": rule.category_id,
            "priority": rule.priority,
            "source": rule.source.name(),
        })
    });
    let mut suppressed: Vec<_> = vault.suppressed_rules().unwrap().into_iter().collect();
    suppressed.sort_unstable();
    let suppressed = all(
        &suppressed,
        |(keyword, category)| json!({ "keyword": keyword, "category": category }),
    );
    Sections::from_iter([
        ("categories".to_owned(), categories.into()),
        ("rules after seeding".to_owned(), rules.into()),
        ("suppressed rules".to_owned(), suppressed.into()),
    ])
}

/// What the user set up.
fn read_choices(vault: &Vault) -> Sections {
    let profiles = all(
        &vault.profiles().unwrap(),
        |profile| json!({ "id": profile.id, "name": profile.name, "color": profile.color }),
    );
    let settings = vault.settings().unwrap().into_iter();
    let settings = settings.map(|(key, value)| json!({ "key": key, "value": value }));
    let changes = vault.recurring_overrides().unwrap().into_values();
    let changes = changes.map(|change| {
        json!({
            "key": change.merchant_key,
            "label": change.label,
            "hidden": change.hidden,
        })
    });
    let series = all(&vault.manual_recurring().unwrap(), |series| {
        json!({
            "id": series.id,
            "label": series.label,
            "category": series.category_id,
            "cadence": series.cadence.name(),
            "amount": series.amount_cents,
            "nextDate": series.next_date.to_string(),
        })
    });
    Sections::from_iter([
        ("profiles".to_owned(), profiles.into()),
        ("settings".to_owned(), settings.collect()),
        ("series changes".to_owned(), changes.collect()),
        ("own series".to_owned(), series.into()),
    ])
}
