//! Fixtures use large DAX constituents as public examples, never anything from a real vault.

use rust_decimal::Decimal;

use super::*;

// Captured from api.boerse-frankfurt.de: SAP SE, XFRA.
const STOCK: &str = r#"{"askLimit":0,"askSize":0,"bidLimit":0,"bidSize":0,"changeToPrevDayAbsolute":5.9400,
 "changeToPrevDayInPercent":3.4500,"instrumentStatus":"Active","isin":"DE0007164600",
 "lastPrice":177.98,"lastPriceIndicator":null,"nominal":false,"open":172.44,
 "timestamp":"2026-08-07T20:00:00Z","timestampLastPrice":"2026-08-07T19:56:23Z"}"#;

// Captured from api.boerse-frankfurt.de: Siemens AG, XETR.
const SECOND_STOCK: &str = r#"{"changeToPrevDayAbsolute":6.7000,"changeToPrevDayInPercent":2.4500,
 "instrumentStatus":"Active","isin":"DE0007236101","lastPrice":279.55,
 "lastPriceIndicator":"R","nominal":false,"open":273.95,"spreadAbsolute":0,
 "timestamp":"2026-08-07T20:00:00Z","timestampLastPrice":"2026-08-07T18:34:46Z",
 "tradingStatus":"Retail Early/Late"}"#;

fn parse(body: &str) -> Option<Quote> {
    parse_quote_box("DE0007164600", "XFRA", body)
}

fn with_price(price: &str) -> Option<Quote> {
    parse(&STOCK.replace(r#""lastPrice":177.98"#, &format!(r#""lastPrice":{price}"#)))
}

#[test]
fn parses_a_per_share_stock_quote() {
    let quote = parse(STOCK).unwrap();
    assert_eq!(quote.price, Decimal::new(17798, 2));
    assert!(quote.per_share);
    assert_eq!(quote.venue, "XFRA");
    assert_eq!(quote.isin, "DE0007164600");
}

#[test]
fn parses_a_quote_carrying_the_optional_trading_status_fields() {
    let quote = parse_quote_box("DE0007236101", "XETR", SECOND_STOCK).unwrap();
    assert_eq!(quote.price, Decimal::new(27955, 2));
    assert!(quote.per_share);
    assert_eq!(quote.venue, "XETR");
}

#[test]
fn an_etf_is_per_share_too() {
    let etf = SECOND_STOCK.replace("DE0007236101", "IE00SYNTHET1");
    assert!(
        parse_quote_box("IE00SYNTHET1", "XETR", &etf)
            .unwrap()
            .per_share
    );
}

#[test]
fn a_percent_quoted_bond_is_flagged_as_not_per_share() {
    let bond = STOCK.replace(r#""nominal":false"#, r#""nominal":true"#);
    assert!(!parse(&bond).unwrap().per_share);
}

#[test]
fn an_inactive_instrument_yields_no_quote() {
    let suspended = STOCK.replace(r#""Active""#, r#""Suspended""#);
    assert_eq!(parse(&suspended), None);
}

#[test]
fn a_missing_null_or_implausible_price_yields_no_quote() {
    assert_eq!(
        parse(r#"{"instrumentStatus":"Active","nominal":false}"#),
        None
    );
    for price in [
        "null", "0", "0.00", "-0.0", "-177.98", "true", r#""n/a""#, "[1]", "1e99",
    ] {
        assert_eq!(with_price(price), None, "{price}");
    }
}

#[test]
fn the_price_keeps_every_digit_of_its_literal_text() {
    let precise = Decimal::from_i128_with_scale(1_234_567_890_123_456_789, 16);
    assert_eq!(with_price("123.4567890123456789").unwrap().price, precise);
    assert_eq!(
        with_price(r#""177.98""#).unwrap().price,
        Decimal::new(17798, 2)
    );
    assert_eq!(
        with_price("1.7798E2").unwrap().price,
        Decimal::new(17798, 2)
    );
}

#[test]
fn malformed_or_unexpected_payloads_yield_no_quote() {
    for body in [
        "",
        "<html>rate limited</html>",
        "[]",
        "null",
        r#"{"instrumentStatus":"Active","lastPrice":1"#,
        r#"{"lastPrice":{"nested":1},"instrumentStatus":"Active"}"#,
    ] {
        assert_eq!(parse(body), None, "{body}");
    }
}

#[test]
fn quote_time_comes_from_the_last_trade_falling_back_to_the_box_timestamp() {
    assert_eq!(parse(STOCK).unwrap().as_of, 1_786_132_583_000);
    let no_trade_time = STOCK.replace(r#""2026-08-07T19:56:23Z""#, "null");
    assert_eq!(parse(&no_trade_time).unwrap().as_of, 1_786_132_800_000);
}

#[test]
fn quote_time_defaults_to_now_without_a_readable_timestamp() {
    let before = Timestamp::now().as_millisecond();
    let quote = parse(r#"{"instrumentStatus":"Active","lastPrice":1,"timestamp":"soon"}"#).unwrap();
    assert!((before..=Timestamp::now().as_millisecond()).contains(&quote.as_of));
}
