//! Money and dates as German bank statements print them.

use std::sync::LazyLock;

use jiff::civil::Date;
use regex::Regex;
use rust_decimal::{Decimal, RoundingStrategy, prelude::ToPrimitive};

use crate::{ImportError, text::trim};

/// Compiles a constant pattern.
pub(crate) fn pattern(source: &str) -> Regex {
    Regex::new(source).expect("the pattern is a valid constant")
}

/// Two-decimal money with optional thousands dots and sign: `1.234,56`, `-22,76`, `300,00`.
static AMOUNT: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^[+-]?(?:[0-9]{1,3}(?:\.[0-9]{3})*|[0-9]+),[0-9]{2}$"));
static CURRENCY_SUFFIX: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?-u:\s)*(?:EUR|USD|CHF|GBP|CAD)(?-u:\s)*$"));
static DATE: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"([0-9]{2})\.([0-9]{2})\.([0-9]{4}|[0-9]{2})"));
static PLAIN_DECIMAL: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^[+-]?(?:[0-9]+(?:\.[0-9]*)?|\.[0-9]+)$"));

/// Whether the text is a two-decimal amount; exchange rates such as `1,1402` are not.
pub fn is_amount(text: &str) -> bool {
    AMOUNT.is_match(trim(trim(text).trim_end_matches(['+', '-'])))
}

/// Parses an amount to signed cents. The sign may lead or, as on card statements, trail.
pub fn amount_to_cents(raw: &str) -> Result<i64, ImportError> {
    let text = trim(raw);
    let (text, trailing_minus) = match text.strip_suffix(['-', '+']) {
        Some(rest) => (trim(rest), text.ends_with('-')),
        None => (text, false),
    };
    let (text, leading_minus) = match text.strip_prefix(['-', '+']) {
        Some(rest) => (trim(rest), text.starts_with('-')),
        None => (text, false),
    };
    let cents = parse_decimal(text)?
        .checked_mul(Decimal::ONE_HUNDRED)
        .map(|cents| cents.round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero))
        .and_then(|cents| cents.to_i64())
        .ok_or(ImportError::InvalidAmount)?;
    Ok(if trailing_minus || leading_minus {
        -cents
    } else {
        cents
    })
}

/// Whether the text is an amount with a currency, for example `1.056,58 EUR`.
pub fn is_currency_amount(text: &str) -> bool {
    let text = trim(text);
    CURRENCY_SUFFIX.is_match(text)
        && text.contains(|c: char| c.is_ascii_digit())
        && text.contains(',')
}

pub fn currency_amount_to_cents(text: &str) -> Result<i64, ImportError> {
    amount_to_cents(&CURRENCY_SUFFIX.replace(trim(text), ""))
}

/// Parses a decimal with an optional currency and keeps its decimal places.
pub fn decimal(text: &str) -> Result<Decimal, ImportError> {
    parse_decimal(&CURRENCY_SUFFIX.replace(trim(text), ""))
}

fn parse_decimal(text: &str) -> Result<Decimal, ImportError> {
    let plain = text.replace(['.', ' '], "").replace(',', ".");
    if !PLAIN_DECIMAL.is_match(&plain) {
        return Err(ImportError::InvalidAmount);
    }
    Decimal::from_str_exact(&plain).map_err(|_| ImportError::InvalidAmount)
}

/// The first `dd.mm.yyyy` or `dd.mm.yy` of the text; two-digit years are 2000 and later. `None`
/// also if that first match is no calendar date.
pub fn find_date(text: &str) -> Option<Date> {
    let (_, [day, month, year]) = DATE.captures(text)?.extract();
    let century = if year.len() == 2 { 2000 } else { 0 };
    let year: i16 = year.parse().ok()?;
    Date::new(century + year, month.parse().ok()?, day.parse().ok()?).ok()
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    #[test]
    fn parses_amounts_with_thousands_and_decimal_separators() {
        assert_eq!(amount_to_cents("3.482,91").unwrap(), 348_291);
        assert_eq!(amount_to_cents("-38,45").unwrap(), -3845);
        assert_eq!(amount_to_cents("275,00").unwrap(), 27500);
        assert_eq!(amount_to_cents("58.213,40").unwrap(), 5_821_340);
    }

    #[test]
    fn handles_the_trailing_sign_of_card_statements() {
        assert_eq!(amount_to_cents("2.884,50 -").unwrap(), -288_450);
        assert_eq!(amount_to_cents("275,00 +").unwrap(), 27500);
    }

    #[test]
    fn rejects_text_that_is_no_number() {
        for text in ["", "-", "abc", "1_000,00", "1,2,3"] {
            assert!(matches!(
                amount_to_cents(text),
                Err(ImportError::InvalidAmount)
            ));
        }
    }

    #[test]
    fn is_amount_accepts_money_but_no_rates_or_integers() {
        assert!(is_amount("3.482,91"));
        assert!(is_amount("-38,45"));
        assert!(!is_amount("1,2537"));
        assert!(!is_amount("1,738204"));
        assert!(!is_amount("3471"));
    }

    #[test]
    fn finds_dotted_dates_with_two_and_four_digit_years() {
        assert_eq!(
            find_date("06.07.2026 Kartenzahlung"),
            Some(date(2026, 7, 6))
        );
        assert_eq!(find_date("22.06.26"), Some(date(2026, 6, 22)));
        assert_eq!(find_date("2026-07-05T21:49"), None);
        assert_eq!(find_date("31.02.2026"), None);
    }

    #[test]
    fn decimals_keep_their_scale() {
        assert_eq!(decimal("2,50000").unwrap().to_string(), "2.50000");
        assert_eq!(decimal("1.250").unwrap().to_string(), "1250");
        assert_eq!(decimal("109,2466 EUR").unwrap().to_string(), "109.2466");
    }
}
