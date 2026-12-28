use rust_decimal::Decimal;

/// Exact decimal from the notation Java's `BigDecimal` reads: sign, digits, point, exponent.
///
/// `None` for anything else, and for values a [`Decimal`] cannot hold without rounding.
pub(crate) fn parse_decimal(text: &str) -> Option<Decimal> {
    let (number, exponent) = match text.split_once(['e', 'E']) {
        Some((number, exponent)) => (number, exponent.parse::<i32>().ok()?),
        None => (text, 0),
    };
    let unsigned = number.strip_prefix(['+', '-']).unwrap_or(number);
    let (integer, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    let digits = || integer.bytes().chain(fraction.bytes());
    if digits().next().is_none() || !digits().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let mantissa = digits().try_fold(0_i128, |value, digit| {
        value.checked_mul(10)?.checked_add(i128::from(digit - b'0'))
    })?;
    let scale = i64::try_from(fraction.len()).ok()? - i64::from(exponent);
    let magnitude = scaled(mantissa, scale)?;
    Some(if number.starts_with('-') {
        -magnitude
    } else {
        magnitude
    })
}

/// `mantissa × 10^-scale`, dropping trailing zeros only where needed to fit.
fn scaled(mut mantissa: i128, mut scale: i64) -> Option<Decimal> {
    if mantissa == 0 {
        return Some(Decimal::ZERO);
    }
    if scale < 0 {
        let factor = 10_i128.checked_pow(u32::try_from(-scale).ok()?)?;
        mantissa = mantissa.checked_mul(factor)?;
        scale = 0;
    }
    let max_scale = i64::from(Decimal::MAX_SCALE);
    while scale > 0
        && mantissa % 10 == 0
        && (scale > max_scale || mantissa > Decimal::MAX.mantissa())
    {
        mantissa /= 10;
        scale -= 1;
    }
    Decimal::try_from_i128_with_scale(mantissa, u32::try_from(scale).ok()?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_big_decimal_notations() {
        for (text, expected) in [
            ("177.98", Decimal::new(17798, 2)),
            ("+1.5", Decimal::new(15, 1)),
            ("-1.5", Decimal::new(-15, 1)),
            (".5", Decimal::new(5, 1)),
            ("5.", Decimal::new(5, 0)),
            ("1.2E+3", Decimal::new(1200, 0)),
            ("125e-3", Decimal::new(125, 3)),
            ("0e999999999", Decimal::ZERO),
            ("100.000000000000000000000000000000", Decimal::new(100, 0)),
        ] {
            assert_eq!(parse_decimal(text), Some(expected), "{text}");
        }
    }

    #[test]
    fn rejects_what_big_decimal_rejects_or_a_decimal_cannot_hold() {
        for text in [
            "", ".", "-", "1_000", " 1", "1,5", "--1", "1.2.3", "e5", "1e", "NaN", "true",
        ] {
            assert_eq!(parse_decimal(text), None, "{text}");
        }
        assert_eq!(parse_decimal("1e40"), None);
        assert_eq!(parse_decimal("0.00000000000000000000000000001"), None);
    }
}
