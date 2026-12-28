//! Money, dates and times as text. The notation is German in both languages, as in the bank
//! statements the numbers come from; only month names follow the language.

use crate::i18n::Language;
use vault_protocol::{CalendarDate, CalendarMonth};

/// `cents` as euros: -2995 is "-29,95 €", with a no-break space before the sign.
pub fn money(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let amount = cents.unsigned_abs();
    let euros = grouped(&(amount / 100).to_string());
    format!("{sign}{euros},{:02}\u{a0}€", amount % 100)
}

/// A number of things: "20.000".
pub fn count(number: usize) -> String {
    grouped(&number.to_string())
}

/// A number with a fixed count of decimals: "0,65". Never "-0,00".
pub fn decimal(value: f64, decimals: usize) -> String {
    let text = format!("{value:.decimals$}").replace('.', ",");
    match text.strip_prefix('-') {
        Some(zero) if zero.chars().all(|digit| matches!(digit, '0' | ',')) => zero.to_owned(),
        _ => text,
    }
}

/// Dots between the thousands.
fn grouped(digits: &str) -> String {
    let mut text = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push('.');
        }
        text.push(digit);
    }
    text
}

pub fn date(date: CalendarDate) -> String {
    format!("{:02}.{:02}.{:04}", date.day(), date.month(), date.year())
}

/// A moment on the user's clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalTime {
    date: CalendarDate,
    hour: u32,
    minute: u32,
}

impl LocalTime {
    /// The moment `millis` after 1970 in the time zone of the system.
    pub fn from_millis(millis: i64) -> Option<Self> {
        #[expect(clippy::cast_precision_loss, reason = "exact for 285,000 years")]
        let millis = millis as f64;
        Self::of(&js_sys::Date::new(&millis.into()))
    }

    pub fn now() -> Option<Self> {
        Self::of(&js_sys::Date::new_0())
    }

    fn of(date: &js_sys::Date) -> Option<Self> {
        let year = i16::try_from(date.get_full_year()).ok()?;
        let month = i8::try_from(date.get_month() + 1).ok()?;
        let day = i8::try_from(date.get_date()).ok()?;
        Some(Self {
            date: CalendarDate::new(year, month, day)?,
            hour: date.get_hours(),
            minute: date.get_minutes(),
        })
    }

    fn time(self) -> String {
        format!("{:02}:{:02}", self.hour, self.minute)
    }
}

pub fn date_time(moment: LocalTime) -> String {
    format!("{} {}", date(moment.date), moment.time())
}

/// The time of a price: without the date if it is of the same day as `now`.
pub fn quote_time(moment: LocalTime, now: LocalTime) -> String {
    if moment.date == now.date {
        moment.time()
    } else {
        date_time(moment)
    }
}

/// Such as "August 2026" or "Dezember 2026".
pub fn month(language: Language, month: CalendarMonth) -> String {
    const ENGLISH: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    const GERMAN: [&str; 12] = [
        "Januar",
        "Februar",
        "März",
        "April",
        "Mai",
        "Juni",
        "Juli",
        "August",
        "September",
        "Oktober",
        "November",
        "Dezember",
    ];
    let names = match language {
        Language::En => ENGLISH,
        Language::De => GERMAN,
    };
    let name = names[usize::from(month.month().unsigned_abs()) - 1];
    format!("{name} {}", month.year())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn money_is_written_as_in_german_statements() {
        for (cents, text) in [
            (0, "0,00\u{a0}€"),
            (-5, "-0,05\u{a0}€"),
            (-2995, "-29,95\u{a0}€"),
            (100_000, "1.000,00\u{a0}€"),
            (123_456_789, "1.234.567,89\u{a0}€"),
            (i64::MIN, "-92.233.720.368.547.758,08\u{a0}€"),
        ] {
            assert_eq!(money(cents), text);
        }
    }

    #[test]
    fn numbers_are_written_as_in_german_statements() {
        assert_eq!(count(999), "999");
        assert_eq!(count(20_000), "20.000");
        assert_eq!(decimal(0.65, 2), "0,65");
        assert_eq!(decimal(-1.2346, 3), "-1,235");
        assert_eq!(decimal(-0.0001, 3), "0,000");
    }

    #[test]
    fn dates_and_times_are_written_day_first() {
        let at = |day, hour| LocalTime {
            date: CalendarDate::new(2026, 8, day).unwrap(),
            hour,
            minute: 5,
        };
        assert_eq!(date(at(3, 9).date), "03.08.2026");
        assert_eq!(date_time(at(3, 9)), "03.08.2026 09:05");
        assert_eq!(quote_time(at(3, 9), at(3, 20)), "09:05");
        assert_eq!(quote_time(at(3, 9), at(4, 0)), "03.08.2026 09:05");
    }

    #[test]
    fn months_are_named_in_the_language() {
        let named = |language, number| month(language, CalendarMonth::new(2026, number).unwrap());
        assert_eq!(named(Language::En, 8), "August 2026");
        assert_eq!(named(Language::De, 12), "Dezember 2026");
    }
}
