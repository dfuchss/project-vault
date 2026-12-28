use std::{collections::HashMap, sync::Mutex};

use jiff::civil::date;
use rust_decimal::Decimal;
use vault_protocol::{AccountType, QuoteRefresh, StatementCheck};
use vault_quotes::{NoopQuoteProvider, Quote, QuoteProvider};
use vault_store::{BatchKind, NewHolding, NewImportBatch};

use crate::support::{TODAY, TestEngine};

const STATEMENT_DAY: jiff::civil::Date = date(2026, 7, 31);
const QUOTED_AT: i64 = 1_786_132_583_000;
const ISIN: &str = "DE0007164600";

/// Canned prices. Remembers every lookup and runs `during` with each.
struct StubProvider<F: Fn() + Sync> {
    prices: HashMap<&'static str, (&'static str, bool)>,
    asked: Mutex<Vec<String>>,
    during: F,
}

fn provider(prices: &[(&'static str, &'static str)]) -> StubProvider<impl Fn() + Sync> {
    let prices = prices.iter().map(|&(isin, price)| (isin, (price, true)));
    StubProvider {
        prices: prices.collect(),
        asked: Mutex::default(),
        during: || (),
    }
}

impl<F: Fn() + Sync> QuoteProvider for StubProvider<F> {
    fn available(&self) -> bool {
        true
    }

    async fn quote(&self, isin: &str) -> Option<Quote> {
        tokio::task::yield_now().await;
        self.asked.lock().unwrap().push(isin.to_owned());
        (self.during)();
        let (price, per_share) = self.prices.get(isin)?;
        Some(Quote {
            isin: isin.to_owned(),
            price: price.parse::<Decimal>().unwrap(),
            per_share: *per_share,
            venue: "XETR".to_owned(),
            as_of: QUOTED_AT,
        })
    }
}

fn holding(isin: Option<&str>, name: &str, quantity: &str, value: i64) -> NewHolding {
    NewHolding {
        isin: isin.map(str::to_owned),
        wkn: None,
        name: name.to_owned(),
        quantity: quantity.to_owned(),
        price_text: None,
        market_value_cents: value,
        currency: "EUR".to_owned(),
        quote_at: None,
    }
}

fn add_statement(
    test: &TestEngine,
    account: &str,
    day: jiff::civil::Date,
    holdings: &[NewHolding],
) {
    let vault = test.vault();
    let batch = NewImportBatch {
        kind: BatchKind::Depot,
        source_name: "depot.pdf".to_owned(),
        institution: Some("ING".to_owned()),
        statement_number: None,
        period_start: None,
        period_end: None,
        valuation_date: Some(day),
        end_balance_cents: Some(180_000),
        reconciled: true,
        item_count: 1,
    };
    let batch = vault.create_batch(account, &batch).unwrap();
    vault
        .store_depot_snapshot(account, Some(day), Some(&batch), holdings)
        .unwrap();
}

/// A Depot that allows live prices, with a statement.
fn depot_with(holdings: &[NewHolding]) -> (TestEngine, String) {
    let test = TestEngine::new();
    let account = test.add_account(AccountType::Depot);
    test.engine.set_live_quotes(&account, true).unwrap();
    add_statement(&test, &account, STATEMENT_DAY, holdings);
    (test, account)
}

fn simple_depot() -> (TestEngine, String) {
    depot_with(&[holding(Some(ISIN), "Blue Chip A", "12", 180_000)])
}

async fn refresh(
    test: &TestEngine,
    account: &str,
    provider: &(impl QuoteProvider + Sync),
) -> QuoteRefresh {
    test.engine.refresh_quotes(provider, account).await.unwrap()
}

#[tokio::test]
async fn each_position_is_worth_its_quantity_times_the_price() {
    let (test, account) = depot_with(&[
        holding(Some(ISIN), "Blue Chip A", "12", 180_000),
        holding(Some("DE0007236101"), "Blue Chip B", "4", 100_000),
    ]);
    let provider = provider(&[(ISIN, "177.98"), ("DE0007236101", "279.55")]);
    let outcome = refresh(&test, &account, &provider).await;
    let total_cents = 213_576 + 111_820;
    assert_eq!(
        outcome,
        QuoteRefresh::Refreshed {
            repriced: 2,
            carried: 0,
            total_cents,
        }
    );
    assert_eq!(*provider.asked.lock().unwrap(), [ISIN, "DE0007236101"]);

    let view = test.engine.account_view(&account).unwrap();
    assert_eq!(view.account.balance_cents, Some(total_cents));
    let depot = view.depot.unwrap();
    let live: Vec<bool> = depot.snapshots.iter().map(|entry| entry.is_live).collect();
    assert_eq!(live, [true, false]);
    let checks: Vec<_> = view.imports.iter().map(|batch| batch.check).collect();
    assert_eq!(checks, [None, Some(StatementCheck::Passed)]);
    let newest = depot.newest.unwrap();
    assert_eq!(newest.total_cents, total_cents);
    let first = &newest.holdings[0];
    assert_eq!(first.quantity, "12");
    assert_eq!(first.price.as_deref(), Some("177.98"));
    assert_eq!(first.market_value_cents, 213_576);
    assert_eq!(first.quoted_at, Some(QUOTED_AT));

    let statement_day = depot.snapshots[1].date;
    let statement = test.engine.depot_snapshot(&account, statement_day).unwrap();
    assert_eq!(statement.total_cents, 280_000);
    assert_eq!(statement.holdings[0].quoted_at, None);
}

#[tokio::test]
async fn a_position_without_a_safe_price_keeps_its_value() {
    let dollars = NewHolding {
        currency: "USD".to_owned(),
        ..holding(Some("US0000000000"), "Dollars", "10", 90_000)
    };
    let (test, account) = depot_with(&[
        holding(Some(ISIN), "Blue Chip A", "12", 180_000),
        holding(Some("DE000SYNTHBD1"), "Bund", "5000", 500_000),
        dollars,
        holding(None, "No ISIN", "1", 25_000),
        holding(Some("DE000UNKNOWN1"), "Unlisted", "3", 30_000),
    ]);
    let mut provider = provider(&[(ISIN, "177.98"), ("US0000000000", "500.00")]);
    provider.prices.insert("DE000SYNTHBD1", ("98.75", false));
    let outcome = refresh(&test, &account, &provider).await;
    assert_eq!(
        outcome,
        QuoteRefresh::Refreshed {
            repriced: 1,
            carried: 4,
            total_cents: 213_576 + 500_000 + 90_000 + 25_000 + 30_000,
        }
    );
    // What cannot be used is not even asked for.
    let asked = provider.asked.lock().unwrap();
    assert_eq!(*asked, ["DE000SYNTHBD1", ISIN, "DE000UNKNOWN1"]);
}

#[tokio::test]
async fn a_second_refresh_replaces_the_first() {
    let (test, account) = simple_depot();
    refresh(&test, &account, &provider(&[(ISIN, "177.98")])).await;
    refresh(&test, &account, &provider(&[(ISIN, "180.00")])).await;
    let view = test.engine.account_view(&account).unwrap();
    assert_eq!(view.imports.len(), 2);
    assert_eq!(view.account.balance_cents, Some(216_000));
    assert_eq!(view.depot.unwrap().newest.unwrap().holdings.len(), 1);

    // On the next day the statement is still what counts, not the last refresh.
    let engine = test.engine.with_today(date(2026, 8, 10));
    let provider = provider(&[(ISIN, "100.00")]);
    let outcome = engine.refresh_quotes(&provider, &account).await.unwrap();
    assert!(matches!(
        outcome,
        QuoteRefresh::Refreshed {
            total_cents: 120_000,
            ..
        }
    ));
}

#[tokio::test]
async fn nothing_is_fetched_when_the_result_could_not_be_stored() {
    let (test, account) = simple_depot();
    let quotes = provider(&[(ISIN, "177.98")]);
    test.engine.set_live_quotes(&account, false).unwrap();
    let outcome = refresh(&test, &account, &quotes).await;
    assert_eq!(outcome, QuoteRefresh::Unavailable);

    test.engine.set_live_quotes(&account, true).unwrap();
    let holdings = [holding(Some(ISIN), "Blue Chip A", "12", 180_000)];
    add_statement(&test, &account, TODAY, &holdings);
    let outcome = refresh(&test, &account, &quotes).await;
    assert_eq!(outcome, QuoteRefresh::StatementToday);

    let empty = test.add_account(AccountType::Depot);
    test.engine.set_live_quotes(&empty, true).unwrap();
    let outcome = refresh(&test, &empty, &quotes).await;
    assert_eq!(outcome, QuoteRefresh::NoStatement);
    assert!(quotes.asked.lock().unwrap().is_empty());

    let outcome = refresh(&test, &account, &NoopQuoteProvider).await;
    assert_eq!(outcome, QuoteRefresh::Unavailable);
}

#[tokio::test]
async fn without_any_price_nothing_is_stored() {
    let (test, account) = simple_depot();
    let outcome = refresh(&test, &account, &provider(&[])).await;
    assert_eq!(outcome, QuoteRefresh::NoQuotes);
    let view = test.engine.account_view(&account).unwrap();
    assert_eq!(view.imports.len(), 1);
}

#[tokio::test]
async fn a_change_during_the_lookups_drops_the_prices() {
    let (test, account) = simple_depot();
    let import = || {
        let newer = [holding(Some(ISIN), "Blue Chip A", "20", 300_000)];
        add_statement(&test, &account, date(2026, 8, 5), &newer);
    };
    let interrupted = StubProvider {
        prices: HashMap::from([(ISIN, ("177.98", true))]),
        asked: Mutex::default(),
        during: import,
    };
    let outcome = refresh(&test, &account, &interrupted).await;
    assert_eq!(outcome, QuoteRefresh::Superseded);

    let opt_out = StubProvider {
        prices: HashMap::from([(ISIN, ("177.98", true))]),
        asked: Mutex::default(),
        during: || test.engine.set_live_quotes(&account, false).unwrap(),
    };
    let outcome = refresh(&test, &account, &opt_out).await;
    assert_eq!(outcome, QuoteRefresh::Unavailable);
    let live = test.vault().live_valuation_dates(&account).unwrap();
    assert!(live.is_empty());
}
