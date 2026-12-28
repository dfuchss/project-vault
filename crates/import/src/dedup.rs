//! Keys that keep a repeated import from creating duplicates.

use std::{fmt::Write, sync::LazyLock};

use jiff::civil::{Date, date};
use regex::Regex;
use sha2::{Digest, Sha256};

use crate::{ParsedTransaction, german_formats::pattern, text::trim};

static WHITESPACE: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?-u:\s)+"));

/// The two keys of a stored or candidate transaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DedupKeys {
    pub content_hash: String,
    pub coarse_key: String,
}

impl From<&ParsedTransaction> for DedupKeys {
    fn from(transaction: &ParsedTransaction) -> Self {
        Self {
            content_hash: content_hash(transaction),
            coarse_key: coarse_key(transaction.booking_date, transaction.amount_cents),
        }
    }
}

/// The hash of a transaction's dates, amount, counterparty and purpose. Vaults store it, so its
/// input format is frozen.
pub fn content_hash(transaction: &ParsedTransaction) -> String {
    let key = [
        transaction.booking_date.to_string(),
        transaction
            .value_date
            .map_or_else(String::new, |date| date.to_string()),
        transaction.amount_cents.to_string(),
        normalize(transaction.counterparty.as_deref().unwrap_or_default()),
        normalize(&transaction.purpose),
    ]
    .join("|");
    let digest = Sha256::digest(key.as_bytes());
    digest.iter().fold(String::new(), |mut hex, byte| {
        // Writing to a string cannot fail.
        let _ = write!(hex, "{byte:02x}");
        hex
    })
}

/// A key that does not depend on the source: a CSV export and the later PDF rarely share their
/// texts, but always the booking date (as days since 1970) and the amount.
pub fn coarse_key(booking_date: Date, amount_cents: i64) -> String {
    let epoch_day = booking_date
        .duration_since(date(1970, 1, 1))
        .as_hours()
        .div_euclid(24);
    format!("{epoch_day}|{amount_cents}")
}

/// Which candidates duplicate a stored transaction: by content hash, else by coarse key. Each
/// stored transaction is used up by at most one candidate, so two real transactions of the same
/// day and amount are not merged.
pub fn duplicate_flags(stored: &[DedupKeys], candidates: &[DedupKeys]) -> Vec<bool> {
    let mut pool: Vec<&DedupKeys> = stored.iter().collect();
    let mut is_duplicate = |candidate: &DedupKeys| {
        let position = pool
            .iter()
            .position(|keys| keys.content_hash == candidate.content_hash)
            .or_else(|| {
                pool.iter()
                    .position(|keys| keys.coarse_key == candidate.coarse_key)
            });
        position.map(|index| pool.remove(index)).is_some()
    };
    candidates.iter().map(&mut is_duplicate).collect()
}

fn normalize(text: &str) -> String {
    let upper = text.to_uppercase();
    trim(&WHITESPACE.replace_all(&upper, " ")).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn transaction(amount_cents: i64, counterparty: &str, purpose: &str) -> ParsedTransaction {
        ParsedTransaction {
            booking_date: date(2026, 8, 7),
            value_date: None,
            amount_cents,
            counterparty: Some(counterparty.to_owned()),
            purpose: purpose.to_owned(),
            raw_text: purpose.to_owned(),
            booking_type: None,
        }
    }

    fn keys(content_hash: &str, coarse_key: &str) -> DedupKeys {
        DedupKeys {
            content_hash: content_hash.to_owned(),
            coarse_key: coarse_key.to_owned(),
        }
    }

    #[test]
    fn content_hash_is_normalized_and_distinguishes_rows() {
        let hash = content_hash(&transaction(-2784, "REWE", "Einkauf"));
        assert_eq!(
            hash,
            content_hash(&transaction(-2784, "rewe", "  einkauf "))
        );
        assert_ne!(hash, content_hash(&transaction(-3010, "REWE", "Einkauf")));
    }

    #[test]
    fn coarse_key_is_the_epoch_day_and_the_amount() {
        assert_eq!(coarse_key(date(2026, 8, 7), -2784), "20672|-2784");
        assert_eq!(coarse_key(date(1969, 12, 31), 5), "-1|5");
        assert_ne!(
            coarse_key(date(2026, 8, 8), -2784),
            coarse_key(date(2026, 8, 7), -2784)
        );
    }

    #[test]
    fn a_duplicate_from_another_source_is_caught_by_the_coarse_key() {
        assert_eq!(
            duplicate_flags(&[keys("csv", "1|-5")], &[keys("pdf", "1|-5")]),
            [true]
        );
    }

    #[test]
    fn rows_of_the_same_day_and_amount_match_one_to_one() {
        let candidates = [keys("pdf-a", "1|-5"), keys("pdf-b", "1|-5")];
        assert_eq!(
            duplicate_flags(&[keys("stored", "1|-5")], &candidates),
            [true, false]
        );
    }

    #[test]
    fn an_exact_match_uses_up_its_own_row() {
        let stored = [keys("x", "1|-5"), keys("y", "1|-5")];
        let candidates = [keys("y", "1|-5"), keys("z", "1|-5"), keys("w", "1|-5")];
        assert_eq!(duplicate_flags(&stored, &candidates), [true, true, false]);
    }

    #[test]
    fn new_rows_are_not_flagged() {
        assert_eq!(
            duplicate_flags(&[keys("a", "1|-5")], &[keys("b", "2|-5")]),
            [false]
        );
    }
}
