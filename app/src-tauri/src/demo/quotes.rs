//! Prices for the tests: the same every time, and without a network.

use std::future::{Future, ready};

use rust_decimal::Decimal;
use vault_quotes::{Quote, QuoteProvider};

/// Gives every security a price that follows from its ISIN. Those starting with `XS` have none,
/// so that a refresh also carries a position over.
pub(crate) struct StubQuotes;

impl QuoteProvider for StubQuotes {
    fn available(&self) -> bool {
        true
    }

    fn quote(&self, isin: &str) -> impl Future<Output = Option<Quote>> + Send {
        let sum: u32 = isin.bytes().map(u32::from).sum();
        ready((!isin.starts_with("XS")).then(|| Quote {
            isin: isin.to_owned(),
            price: Decimal::new(i64::from(50 + sum % 100) * 100 + 25, 2),
            per_share: true,
            venue: "XETR".to_owned(),
            // 2026-07-31 16:00 UTC.
            as_of: 1_785_513_600_000,
        }))
    }
}
