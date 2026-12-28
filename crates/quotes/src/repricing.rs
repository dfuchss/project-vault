//! `quantity × price` in integer cents. Decimal arithmetic only, no floats.

use rust_decimal::prelude::ToPrimitive;
use rust_decimal::{Decimal, RoundingStrategy};

use crate::decimal::parse_decimal;

/// `quantity × price`, rounded half-up (away from zero) to cents. `None` if the quantity is not a
/// number, so a malformed row is skipped rather than valued at zero, or if the result overflows.
pub fn repriced_cents(quantity_text: &str, price: Decimal) -> Option<i64> {
    parse_quantity(quantity_text)?
        .checked_mul(price)?
        .round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero)
        .checked_mul(Decimal::ONE_HUNDRED)?
        .to_i64()
}

/// Reads a stored holding quantity: dot-decimal as imports write it, or German notation.
pub fn parse_quantity(text: &str) -> Option<Decimal> {
    let without_spaces = text.replace([' ', '\u{a0}'], "");
    let cleaned = without_spaces.trim();
    let normalized = if cleaned.contains(',') && cleaned.contains('.') {
        // German: dots group thousands, the comma is the decimal separator.
        cleaned.replace('.', "").replace(',', ".")
    } else {
        cleaned.replace(',', ".")
    };
    parse_decimal(&normalized)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cents(quantity: &str, price: &str) -> Option<i64> {
        repriced_cents(quantity, parse_decimal(price).unwrap())
    }

    #[test]
    fn whole_shares_at_a_two_decimal_price() {
        assert_eq!(cents("12", "177.98"), Some(213_576));
    }

    #[test]
    fn fractional_shares_are_valued_exactly() {
        assert_eq!(cents("0.7215", "128.54"), Some(9274));
    }

    #[test]
    fn a_price_with_more_than_two_decimals_is_not_truncated_before_multiplying() {
        assert_eq!(cents("30", "109.2466"), Some(327_740));
    }

    #[test]
    fn rounding_is_half_up_at_the_cent_boundary() {
        assert_eq!(cents("1", "0.005"), Some(1));
        assert_eq!(cents("3", "0.005"), Some(2));
        // Banker's rounding would give 2 here.
        assert_eq!(cents("5", "0.005"), Some(3));
        assert_eq!(cents("1", "0.0049999999"), Some(0));
    }

    #[test]
    fn negative_halves_round_away_from_zero() {
        assert_eq!(cents("-1", "0.005"), Some(-1));
        assert_eq!(cents("-5", "0.005"), Some(-3));
        assert_eq!(cents("-1", "0.004"), Some(0));
        assert_eq!(cents("-3", "0.615"), Some(-185));
    }

    #[test]
    fn a_classic_float_error_case_stays_exact() {
        assert_eq!(cents("3", "0.615"), Some(185));
    }

    #[test]
    fn large_positions_do_not_overflow() {
        assert_eq!(cents("1000000", "178.00"), Some(17_800_000_000));
    }

    #[test]
    fn a_value_beyond_the_cent_range_yields_nothing() {
        assert_eq!(cents("100000000000000000000", "100"), None);
        assert_eq!(cents("10000000000000000000000000000", "100"), None);
    }

    #[test]
    fn quantity_text_is_read_in_both_plain_and_german_notation() {
        for (text, expected) in [
            ("30.5", Decimal::new(305, 1)),
            ("30,5", Decimal::new(305, 1)),
            ("1.234,5678", Decimal::new(12_345_678, 4)),
            (" 12 ", Decimal::new(12, 0)),
            ("1\u{a0}234", Decimal::new(1234, 0)),
        ] {
            assert_eq!(parse_quantity(text), Some(expected), "{text}");
        }
    }

    #[test]
    fn an_unparsable_quantity_is_skipped_rather_than_valued_at_zero() {
        assert_eq!(cents("", "10"), None);
        assert_eq!(cents("n/a", "10"), None);
    }
}
