//! Small calculations with a defined rounding: the golden files compare their results to the cent.

use std::hash::Hash;

use indexmap::IndexMap;

/// The median; the mean of the middle two (truncated) for an even count, 0 for no values.
pub(crate) fn median(values: impl IntoIterator<Item = i64>) -> i64 {
    let mut sorted: Vec<i64> = values.into_iter().collect();
    sorted.sort_unstable();
    let middle = sorted.len() / 2;
    match sorted.len() {
        0 => 0,
        count if count % 2 == 1 => sorted[middle],
        _ => i64::midpoint(sorted[middle - 1], sorted[middle]),
    }
}

/// The most frequent value; the one seen first on a tie.
pub(crate) fn most_frequent<T: Hash + Eq>(values: impl IntoIterator<Item = T>) -> Option<T> {
    let mut counts: IndexMap<T, usize> = IndexMap::new();
    for value in values {
        *counts.entry(value).or_default() += 1;
    }
    // `max_by_key` returns the last maximum, so the order is reversed.
    let most_frequent = counts.into_iter().rev().max_by_key(|(_, count)| *count);
    most_frequent.map(|(value, _)| value)
}

/// Whole cents as a floating-point number.
#[allow(
    clippy::cast_precision_loss,
    reason = "exact up to 2^53 cents, 90 trillion euros"
)]
pub(crate) fn to_float(cents: i64) -> f64 {
    cents as f64
}

/// Rounds to whole cents, halves towards positive infinity (`f64::round` rounds them away from zero).
#[allow(
    clippy::cast_possible_truncation,
    reason = "the value is already whole, and the cast saturates"
)]
pub(crate) fn round_to_cents(value: f64) -> i64 {
    let floor = value.floor();
    let rounded = if value - floor >= 0.5 {
        floor + 1.0
    } else {
        floor
    };
    rounded as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_median_truncates_towards_zero() {
        assert_eq!(median([]), 0);
        assert_eq!(median([3, 1, 2]), 2);
        assert_eq!(median([1, 2]), 1);
        assert_eq!(median([-1, -2]), -1);
        assert_eq!(median([-2, 1]), 0);
    }

    #[test]
    fn the_first_of_equally_frequent_values_wins() {
        assert_eq!(most_frequent(["b", "a", "c", "a", "b"]), Some("b"));
        assert_eq!(most_frequent::<i64>([]), None);
    }

    #[test]
    fn halves_round_up() {
        assert_eq!(round_to_cents(2.5), 3);
        assert_eq!(round_to_cents(-2.5), -2);
        assert_eq!(round_to_cents(-2.6), -3);
        assert_eq!(round_to_cents(0.499_999_999_999_999_94), 0);
    }
}
