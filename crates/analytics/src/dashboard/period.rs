use std::collections::BTreeSet;

use jiff::civil::{Date, date};

use crate::{Transaction, YearMonth};

/// A period the user can select.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Period {
    AllTime,
    Last3Months,
    Last6Months,
    Last12Months,
    YearToDate,
    Year(i16),
    Month(YearMonth),
    /// Both days are included; a missing one leaves that side open.
    Custom {
        from: Option<Date>,
        to: Option<Date>,
    },
}

impl Period {
    /// The selection to start with: the latest month with transactions.
    pub fn initial(transactions: &[Transaction]) -> Self {
        let latest = transactions
            .iter()
            .map(|transaction| transaction.date)
            .max();
        latest.map_or(Self::AllTime, |date| Self::Month(date.into()))
    }

    /// The days of the period as of `today`.
    ///
    /// The last N months are whole calendar months including the current one, so that they match the
    /// monthly cash flow. Only the year to date ends today.
    pub fn resolve(self, today: Date) -> DateRange {
        match self {
            Self::AllTime => DateRange::default(),
            Self::Last3Months => last_months(today, 3),
            Self::Last6Months => last_months(today, 6),
            Self::Last12Months => last_months(today, 12),
            Self::YearToDate => DateRange::closed(today.first_of_year(), today),
            Self::Year(year) => {
                let year = year.clamp(Date::MIN.year(), Date::MAX.year());
                DateRange::closed(date(year, 1, 1), date(year, 12, 31))
            }
            Self::Month(month) => DateRange::closed(month.first_day(), month.last_day()),
            // Typed the wrong way round, the range would select nothing.
            Self::Custom {
                from: Some(from),
                to: Some(to),
            } if from > to => DateRange::closed(to, from),
            Self::Custom { from, to } => DateRange { from, to },
        }
    }
}

fn last_months(today: Date, months: i32) -> DateRange {
    let current = YearMonth::from(today);
    DateRange::closed(
        current.plus_months(1 - months).first_day(),
        current.last_day(),
    )
}

/// A range of days including both ends; a missing end is open.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DateRange {
    pub from: Option<Date>,
    pub to: Option<Date>,
}

impl DateRange {
    fn closed(from: Date, to: Date) -> Self {
        Self {
            from: Some(from),
            to: Some(to),
        }
    }

    pub fn contains(self, date: Date) -> bool {
        self.from.is_none_or(|from| date >= from) && self.to.is_none_or(|to| date <= to)
    }

    /// The transactions inside the range, in their order.
    pub fn select(self, transactions: &[Transaction]) -> impl Iterator<Item = &Transaction> {
        transactions
            .iter()
            .filter(move |transaction| self.contains(transaction.date))
    }
}

/// The months with transactions, newest first.
pub fn months_with_data(transactions: &[Transaction]) -> Vec<YearMonth> {
    newest_first(
        transactions
            .iter()
            .map(|transaction| transaction.date.into()),
    )
}

/// The years with transactions, newest first.
pub fn years_with_data(transactions: &[Transaction]) -> Vec<i16> {
    newest_first(
        transactions
            .iter()
            .map(|transaction| transaction.date.year()),
    )
}

fn newest_first<T: Ord>(values: impl Iterator<Item = T>) -> Vec<T> {
    let distinct: BTreeSet<T> = values.collect();
    distinct.into_iter().rev().collect()
}
