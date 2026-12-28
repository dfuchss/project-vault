use std::collections::BTreeSet;

use jiff::civil::date;
use vault_store::{BatchKind, NewHolding};

use crate::support::{TestVault, add_depot, batch, holding};

const QUOTED_AT: i64 = 1_786_132_583_000;

#[test]
fn snapshots_are_kept_by_date_and_replaced_on_the_same_date() {
    let test = TestVault::new();
    let vault = &test.vault;
    let depot = add_depot(vault);
    let (march, april) = (date(2026, 3, 31), date(2026, 4, 30));
    let store = |day, holdings: &[NewHolding]| {
        vault
            .store_depot_snapshot(&depot, Some(day), None, holdings)
            .unwrap();
    };
    store(
        march,
        &[
            holding("ACME", "10", 63_000),
            holding("ETF", "2.50000", 63_000),
        ],
    );
    store(april, &[holding("ACME", "12", 88_000)]);

    assert_eq!(vault.latest_holdings(&depot).unwrap().len(), 1);
    assert_eq!(vault.valuation_dates(&depot).unwrap(), [april, march]);
    let quantities: Vec<String> = vault
        .holdings_for_valuation_date(&depot, march)
        .unwrap()
        .into_iter()
        .map(|position| position.quantity)
        .collect();
    assert_eq!(quantities, ["10", "2.50000"]);

    store(march, &[holding("ACME", "9", 51_000)]);
    let replaced = vault.holdings_for_valuation_date(&depot, march).unwrap();
    assert_eq!(replaced.len(), 1);
    assert_eq!(vault.valuation_dates(&depot).unwrap().len(), 2);
}

#[test]
fn snapshots_without_a_date_replace_nothing() {
    let test = TestVault::new();
    let depot = add_depot(&test.vault);
    for _ in 0..2 {
        test.vault
            .store_depot_snapshot(&depot, None, None, &[holding("ACME", "1", 1)])
            .unwrap();
    }
    assert_eq!(crate::support::count(&test.raw(), "holding"), 2);
    assert!(test.vault.latest_holdings(&depot).unwrap().is_empty());
    assert!(test.vault.valuation_dates(&depot).unwrap().is_empty());
}

#[test]
fn live_snapshots_differ_from_imported_ones() {
    let test = TestVault::new();
    let vault = &test.vault;
    let depot = add_depot(vault);
    let (statement_day, live_day) = (date(2026, 7, 31), date(2026, 8, 9));
    let statement = vault
        .create_batch(&depot, &batch(BatchKind::Depot, 126_000))
        .unwrap();
    vault
        .store_depot_snapshot(
            &depot,
            Some(statement_day),
            Some(&statement),
            &[holding("ACME", "10", 126_000)],
        )
        .unwrap();
    let live = vault
        .create_batch(&depot, &batch(BatchKind::Live, 130_000))
        .unwrap();
    let quoted = NewHolding {
        quote_at: Some(QUOTED_AT),
        ..holding("ACME", "10", 130_000)
    };
    vault
        .store_depot_snapshot(&depot, Some(live_day), Some(&live), &[quoted])
        .unwrap();

    assert_eq!(
        vault.statement_valuation_dates(&depot).unwrap(),
        [statement_day]
    );
    assert_eq!(
        vault.live_valuation_dates(&depot).unwrap(),
        BTreeSet::from([live_day])
    );
    assert_eq!(
        vault.latest_holdings(&depot).unwrap()[0].quote_at,
        Some(QUOTED_AT)
    );
    assert_eq!(vault.current_balance_cents(&depot).unwrap(), Some(130_000));

    // Deleting the live batch brings the statement value back.
    vault.delete_batch(&live).unwrap();
    assert_eq!(vault.current_balance_cents(&depot).unwrap(), Some(126_000));
    assert!(vault.live_valuation_dates(&depot).unwrap().is_empty());
    assert_eq!(vault.valuation_dates(&depot).unwrap(), [statement_day]);
}

#[test]
fn holdings_without_a_batch_count_as_statement_data() {
    let test = TestVault::new();
    let depot = add_depot(&test.vault);
    let day = date(2026, 5, 31);
    test.vault
        .store_depot_snapshot(&depot, Some(day), None, &[holding("ACME", "10", 63_000)])
        .unwrap();
    assert_eq!(test.vault.statement_valuation_dates(&depot).unwrap(), [day]);
    assert!(test.vault.live_valuation_dates(&depot).unwrap().is_empty());
}
