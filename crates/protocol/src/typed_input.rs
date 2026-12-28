//! Reads amounts and dates as people type them. `None` means "no bound", so a half-typed value
//! never empties a list.

use crate::{CalendarDate, CalendarMonth, calendar::number};

/// Reads an amount as cents. With a comma, that is the decimal mark and dots group thousands;
/// otherwise a dot is the decimal mark. Halves of a cent round away from zero.
pub fn parse_amount(text: &str) -> Option<i64> {
    let mut cleaned = text.trim().replace(['€', ' ', '\u{a0}'], "");
    if cleaned.contains(',') {
        cleaned = cleaned.replace('.', "").replace(',', ".");
    }
    let unsigned = cleaned.strip_prefix(['+', '-']).unwrap_or(&cleaned);
    let (whole, decimals) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    let mut digits = whole.bytes().chain(decimals.bytes()).peekable();
    if digits.peek().is_none() || !digits.all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let decimal = |index: usize| {
        let digit = decimals.as_bytes().get(index);
        i64::from(digit.map_or(0, |digit| digit - b'0'))
    };
    let euros: i64 = if whole.is_empty() {
        0
    } else {
        whole.parse().ok()?
    };
    let cents = euros
        .checked_mul(100)?
        .checked_add(decimal(0) * 10 + decimal(1) + i64::from(decimal(2) >= 5))?;
    Some(if cleaned.starts_with('-') {
        -cents
    } else {
        cents
    })
}

/// Reads a date as `dd.mm.yyyy`, like the statements write it, or as ISO `yyyy-mm-dd`. In the
/// first form a day after the end of the month means its last day, so `31.06.2026` is a usable
/// bound.
pub fn parse_date(text: &str) -> Option<CalendarDate> {
    let text = text.trim();
    parse_german_date(text).or_else(|| text.parse().ok())
}

fn parse_german_date(text: &str) -> Option<CalendarDate> {
    let (day, rest) = text.split_once('.')?;
    let (month, year) = rest.split_once('.')?;
    let year = number(year, 4).filter(|year| *year > 0)?;
    let month = CalendarMonth::new(year, number(month, 2)?)?;
    let day: i8 = number(day, 2).filter(|day| *day <= 31)?;
    CalendarDate::new(year, month.month(), day.min(month.days()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amounts_are_read_the_way_people_write_them() {
        for (text, cents) in [
            ("12,50", Some(1250)),
            ("12.50", Some(1250)),
            ("1.234,56", Some(123_456)),
            (" -25 € ", Some(-2500)),
            ("20", Some(2000)),
            (",5", Some(50)),
            ("5,", Some(500)),
            ("0,005", Some(1)),
            ("-0,005", Some(-1)),
            ("", None),
            ("-", None),
            (",", None),
            ("abc", None),
            ("1,2,3", None),
            ("99999999999999999999", None),
        ] {
            assert_eq!(parse_amount(text), cents, "{text}");
        }
    }

    #[test]
    fn dates_are_read_in_the_statement_format_and_iso() {
        let date = CalendarDate::new;
        for (text, expected) in [
            ("14.06.2026", date(2026, 6, 14)),
            (" 2026-06-14 ", date(2026, 6, 14)),
            ("31.02.2026", date(2026, 2, 28)),
            ("2026-02-31", None),
            ("32.01.2026", None),
            ("14.06.", None),
            ("14.6.2026", None),
            ("14.06.26", None),
            ("", None),
        ] {
            assert_eq!(parse_date(text), expected, "{text}");
        }
    }
}
