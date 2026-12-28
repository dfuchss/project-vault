//! Calendar arithmetic. Dates beyond the year 9999 saturate.

use std::fmt;

use jiff::{ToSpan, civil::Date};

/// A calendar month.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct YearMonth {
    first_day: Date,
}

impl YearMonth {
    /// `None` unless the month is 1 to 12 and the year -9999 to 9999.
    pub fn new(year: i16, month: i8) -> Option<Self> {
        let first_day = Date::new(year, month, 1).ok()?;
        Some(Self { first_day })
    }

    pub fn year(self) -> i16 {
        self.first_day.year()
    }

    /// 1 to 12.
    pub fn month(self) -> i8 {
        self.first_day.month()
    }

    pub fn first_day(self) -> Date {
        self.first_day
    }

    pub fn last_day(self) -> Date {
        self.first_day.last_of_month()
    }

    #[must_use]
    pub fn plus_months(self, months: i32) -> Self {
        plus_months(self.first_day, months).into()
    }

    /// The number of months from `self` to `other`, negative if `other` is earlier.
    pub(crate) fn months_until(self, other: Self) -> i32 {
        let years = i32::from(other.year()) - i32::from(self.year());
        years * 12 + i32::from(other.month()) - i32::from(self.month())
    }
}

impl From<Date> for YearMonth {
    fn from(date: Date) -> Self {
        Self {
            first_day: date.first_of_month(),
        }
    }
}

/// `2026-08`.
impl fmt::Display for YearMonth {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:04}-{:02}", self.year(), self.month())
    }
}

impl fmt::Debug for YearMonth {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, formatter)
    }
}

/// The same day `months` later, or the last day of that month if it is shorter.
pub(crate) fn plus_months(date: Date, months: i32) -> Date {
    date.saturating_add(months.months())
}

pub(crate) fn plus_days(date: Date, days: i32) -> Date {
    date.saturating_add(days.days())
}

/// The number of days from `start` to `end`, negative if `end` is earlier.
pub(crate) fn days_between(start: Date, end: Date) -> i64 {
    end.duration_since(start).as_hours() / 24
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    #[test]
    fn months_are_added_with_the_day_clamped() {
        assert_eq!(plus_months(date(2026, 1, 31), 1), date(2026, 2, 28));
        assert_eq!(plus_months(date(2024, 2, 29), 12), date(2025, 2, 28));
        assert_eq!(plus_months(date(2026, 3, 31), -1), date(2026, 2, 28));
        assert_eq!(plus_months(date(9999, 12, 1), 1), Date::MAX);
    }

    #[test]
    fn months_until_is_signed() {
        let march = YearMonth::from(date(2026, 3, 31));
        assert_eq!(march.months_until(date(2027, 1, 1).into()), 10);
        assert_eq!(march.months_until(date(2025, 12, 31).into()), -3);
        assert_eq!(march.plus_months(-3).to_string(), "2025-12");
    }

    #[test]
    fn days_between_is_signed() {
        assert_eq!(days_between(date(2024, 2, 28), date(2024, 3, 1)), 2);
        assert_eq!(days_between(date(2024, 3, 1), date(2024, 2, 28)), -2);
    }
}
