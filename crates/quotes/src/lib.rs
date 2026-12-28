//! Live security prices, the only networked crate.
//!
//! Only an ISIN ever leaves the device. Every failure is "no quote", never an error.

mod boerse_frankfurt;
mod decimal;
mod provider;
mod quote_box;
mod repricing;

pub use boerse_frankfurt::BoerseFrankfurtQuoteProvider;
pub use provider::{NoopQuoteProvider, Quote, QuoteProvider};
pub use quote_box::parse_quote_box;
pub use repricing::{parse_quantity, repriced_cents};
