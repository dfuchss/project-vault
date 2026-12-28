//! The `quote_box/single` payload contract, separate from HTTP so it is testable offline.

use std::collections::HashMap;

use jiff::Timestamp;
use serde_json::value::RawValue;

use crate::decimal::parse_decimal;
use crate::provider::Quote;

type Fields<'a> = HashMap<String, &'a RawValue>;

/// Reads a `quote_box/single` payload.
///
/// `None` for anything unusable: malformed JSON, a missing, non-numeric or non-positive
/// `lastPrice`, or an instrument the venue does not currently report as `Active`.
pub fn parse_quote_box(isin: &str, venue: &str, body: &str) -> Option<Quote> {
    let fields: Fields = serde_json::from_str(body).ok()?;
    if text(&fields, "instrumentStatus")? != "Active" {
        return None;
    }
    let price = parse_decimal(&text(&fields, "lastPrice")?)?;
    if price.is_sign_negative() || price.is_zero() {
        return None;
    }
    Some(Quote {
        isin: isin.to_owned(),
        price,
        // `nominal: true` is percent-of-par quotation; anything else is a per-share price.
        per_share: text(&fields, "nominal").as_deref() != Some("true"),
        venue: venue.to_owned(),
        as_of: epoch_millis(&fields, "timestampLastPrice")
            .or_else(|| epoch_millis(&fields, "timestamp"))
            .unwrap_or_else(|| Timestamp::now().as_millisecond()),
    })
}

/// A string's content or a number's or boolean's literal text; `None` when absent, `null`, or not
/// a primitive.
fn text(fields: &Fields, key: &str) -> Option<String> {
    let raw = fields.get(key)?.get();
    match raw.bytes().next()? {
        b'"' => serde_json::from_str(raw).ok(),
        b'{' | b'[' => None,
        _ => (raw != "null").then(|| raw.to_owned()),
    }
}

fn epoch_millis(fields: &Fields, key: &str) -> Option<i64> {
    let timestamp: Timestamp = text(fields, key)?.parse().ok()?;
    Some(timestamp.as_millisecond())
}

#[cfg(test)]
mod tests;
