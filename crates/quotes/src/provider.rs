use std::future::{Future, ready};

use rust_decimal::Decimal;

/// A current price for one security, as reported by a trading venue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quote {
    pub isin: String,
    pub price: Decimal,
    /// True for an amount per share (stocks, ETFs): a position is worth `quantity × price`.
    /// False for percent-of-par quotation (bonds), which must never be repriced.
    pub per_share: bool,
    /// Market Identifier Code of the venue the price came from, e.g. `XETR`.
    pub venue: String,
    /// Epoch millis of the trade this price refers to.
    pub as_of: i64,
}

/// Looks up the current price of a security by ISIN.
pub trait QuoteProvider {
    /// Whether this provider can attempt lookups at all. Says nothing about network reachability.
    fn available(&self) -> bool;

    /// The current price for `isin`, or `None` if this provider has none.
    fn quote(&self, isin: &str) -> impl Future<Output = Option<Quote>> + Send;
}

/// The default: no network, no quotes.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoopQuoteProvider;

impl QuoteProvider for NoopQuoteProvider {
    fn available(&self) -> bool {
        false
    }

    fn quote(&self, _isin: &str) -> impl Future<Output = Option<Quote>> + Send {
        ready(None)
    }
}
