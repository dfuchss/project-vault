//! Dates without a time, as ISO texts on the wire. They compare, print and move by
//! whole months; all other calendar arithmetic happens in the backend.

use std::{fmt, str::FromStr};

use serde::{Deserialize, Serialize};

/// A day, such as `2026-08-07`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct CalendarDate {
    month: CalendarMonth,
    day: i8,
}

/// A month, such as `2026-08`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct CalendarMonth {
    year: i16,
    month: i8,
}

/// The text or the numbers name no day or month.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidDate;

impl CalendarDate {
    /// `None` if there is no such day.
    pub fn new(year: i16, month: i8, day: i8) -> Option<Self> {
        let month = CalendarMonth::new(year, month)?;
        (1..=month.days())
            .contains(&day)
            .then_some(Self { month, day })
    }

    pub const fn year(self) -> i16 {
        self.month.year
    }

    /// 1 to 12.
    pub const fn month(self) -> i8 {
        self.month.month
    }

    pub const fn day(self) -> i8 {
        self.day
    }

    pub const fn calendar_month(self) -> CalendarMonth {
        self.month
    }

    /// The same day `months` later (or earlier), or the last day of a month that is too short.
    /// `None` outside the calendar.
    pub fn plus_months(self, months: i32) -> Option<Self> {
        let index = i32::from(self.year()) * 12 + i32::from(self.month()) - 1;
        let index = index.checked_add(months)?;
        let year = i16::try_from(index.div_euclid(12)).ok()?;
        let number = i8::try_from(index.rem_euclid(12) + 1).ok()?;
        let month = CalendarMonth::new(year, number)?;
        Some(Self {
            month,
            day: self.day.min(month.days()),
        })
    }
}

impl CalendarMonth {
    /// `None` unless the month is 1 to 12 and the year -9999 to 9999.
    pub fn new(year: i16, month: i8) -> Option<Self> {
        let is_valid = (-9999..=9999).contains(&year) && (1..=12).contains(&month);
        is_valid.then_some(Self { year, month })
    }

    pub const fn year(self) -> i16 {
        self.year
    }

    /// 1 to 12.
    pub const fn month(self) -> i8 {
        self.month
    }

    /// The number of days.
    pub const fn days(self) -> i8 {
        match self.month {
            2 if self.year % 4 == 0 && (self.year % 100 != 0 || self.year % 400 == 0) => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        }
    }
}

impl fmt::Display for CalendarMonth {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.year < 0 { "-" } else { "" };
        write!(
            formatter,
            "{sign}{:04}-{:02}",
            self.year.unsigned_abs(),
            self.month
        )
    }
}

impl fmt::Display for CalendarDate {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}-{:02}", self.month, self.day)
    }
}

impl FromStr for CalendarMonth {
    type Err = InvalidDate;

    fn from_str(text: &str) -> Result<Self, InvalidDate> {
        let (year, month) = text.rsplit_once('-').ok_or(InvalidDate)?;
        let (sign, digits) = year
            .strip_prefix('-')
            .map_or((1, year), |digits| (-1, digits));
        let year: i16 = number(digits, 4).ok_or(InvalidDate)?;
        let month = number(month, 2).ok_or(InvalidDate)?;
        Self::new(sign * year, month).ok_or(InvalidDate)
    }
}

impl FromStr for CalendarDate {
    type Err = InvalidDate;

    fn from_str(text: &str) -> Result<Self, InvalidDate> {
        let (month, day) = text.rsplit_once('-').ok_or(InvalidDate)?;
        let month: CalendarMonth = month.parse()?;
        let day = number(day, 2).ok_or(InvalidDate)?;
        Self::new(month.year, month.month, day).ok_or(InvalidDate)
    }
}

/// Reads exactly `length` digits.
pub(crate) fn number<T: FromStr>(text: &str, length: usize) -> Option<T> {
    let is_number = text.len() == length && text.bytes().all(|byte| byte.is_ascii_digit());
    is_number.then(|| text.parse().ok()).flatten()
}

impl fmt::Display for InvalidDate {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("not a date")
    }
}

impl std::error::Error for InvalidDate {}

/// The conversions serde uses, and a short debug form.
macro_rules! text_form {
    ($($type:ty),+) => {
        $(impl TryFrom<String> for $type {
            type Error = InvalidDate;

            fn try_from(text: String) -> Result<Self, InvalidDate> {
                text.parse()
            }
        }

        impl From<$type> for String {
            fn from(value: $type) -> Self {
                value.to_string()
            }
        }

        impl fmt::Debug for $type {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                fmt::Display::fmt(self, formatter)
            }
        })+
    };
}

text_form!(CalendarDate, CalendarMonth);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_round_trip_as_iso_text() {
        for text in ["2026-08-07", "2024-02-29", "0001-01-01", "-0044-03-15"] {
            let date: CalendarDate = text.parse().unwrap();
            assert_eq!(date.to_string(), text);
            let json = serde_json::to_string(&date).unwrap();
            assert_eq!(json, format!("\"{text}\""));
            assert_eq!(serde_json::from_str::<CalendarDate>(&json).unwrap(), date);
        }
    }

    #[test]
    fn days_that_do_not_exist_are_refused() {
        for text in [
            "",
            "2026-02-29",
            "1900-02-29",
            "2026-13-01",
            "2026-1-01",
            "26-01-01",
            "+026-01-01",
        ] {
            assert_eq!(text.parse::<CalendarDate>(), Err(InvalidDate), "{text}");
        }
    }

    #[test]
    fn months_are_added_and_short_ones_end_early() {
        let date = |text: &str| text.parse::<CalendarDate>().unwrap();
        for (from, months, to) in [
            ("2026-07-15", 1, "2026-08-15"),
            ("2026-01-31", 1, "2026-02-28"),
            ("2026-11-30", 3, "2027-02-28"),
            ("2026-01-15", -1, "2025-12-15"),
            ("2024-02-29", 12, "2025-02-28"),
        ] {
            assert_eq!(date(from).plus_months(months), Some(date(to)), "{from}");
        }
        assert_eq!(date("9999-12-01").plus_months(1), None);
        assert_eq!(date("2026-01-01").plus_months(i32::MAX), None);
    }

    #[test]
    fn dates_sort_by_time() {
        let date = |text: &str| text.parse::<CalendarDate>().unwrap();
        assert!(date("2025-12-31") < date("2026-01-01"));
        assert!(date("2026-01-31") < date("2026-02-01"));
        assert_eq!(date("2026-02-01").calendar_month().to_string(), "2026-02");
    }
}
