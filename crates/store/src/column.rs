//! Conversions between stored columns and Rust types.

use jiff::{
    SignedDuration,
    civil::{Date, date},
};
use rusqlite::Row;

use crate::StoreError;

const EPOCH: Date = date(1970, 1, 1);

/// Dates are stored as days since 1970.
pub(crate) fn epoch_day(date: Date) -> i64 {
    date.duration_since(EPOCH).as_hours() / 24
}

pub(crate) fn read_date(row: &Row<'_>, column: &'static str) -> Result<Date, StoreError> {
    to_date(row.get(column)?, column)
}

pub(crate) fn read_optional_date(
    row: &Row<'_>,
    column: &'static str,
) -> Result<Option<Date>, StoreError> {
    let day: Option<i64> = row.get(column)?;
    day.map(|day| to_date(day, column)).transpose()
}

/// Reads an enum by its stored name; `from_name` is the lookup of that enum.
pub(crate) fn read_name<T>(
    row: &Row<'_>,
    column: &'static str,
    from_name: fn(&str) -> Option<T>,
) -> Result<T, StoreError> {
    let name: String = row.get(column)?;
    from_name(&name).ok_or(StoreError::UnknownName { column })
}

/// Like [`read_name`] for a column whose unknown names do no harm: they read as `None`, so a vault
/// of a newer app version stays usable.
pub(crate) fn read_known_name<T>(
    row: &Row<'_>,
    column: &'static str,
    from_name: fn(&str) -> Option<T>,
) -> Result<Option<T>, StoreError> {
    let name: Option<String> = row.get(column)?;
    Ok(name.as_deref().and_then(from_name))
}

fn to_date(epoch_day: i64, column: &'static str) -> Result<Date, StoreError> {
    epoch_day
        .checked_mul(24)
        .and_then(SignedDuration::try_from_hours)
        .and_then(|since_epoch| EPOCH.checked_add(since_epoch).ok())
        .ok_or(StoreError::InvalidDate { column })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_round_trip_through_epoch_days() {
        for (day, expected) in [
            (20_672, date(2026, 8, 7)),
            (0, EPOCH),
            (-1, date(1969, 12, 31)),
        ] {
            assert_eq!(epoch_day(expected), day);
            assert_eq!(to_date(day, "day").unwrap(), expected);
        }
    }

    #[test]
    fn a_day_out_of_range_is_an_error() {
        for day in [i64::MAX, i64::MIN, 10_000_000] {
            assert!(matches!(
                to_date(day, "day"),
                Err(StoreError::InvalidDate { column: "day" })
            ));
        }
    }
}
