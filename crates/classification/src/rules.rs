//! Tier 1: deterministic keyword rules. Fast, offline and fully explainable.

use std::cmp::{Ordering, Reverse};

use crate::text::{fold, is_digit, is_letter, is_letter_or_digit};

/// How many letters a keyword may be glued to and still count as a whole word.
const MAX_SUFFIX_LETTERS: usize = 2;

/// Where a rule came from. Vaults store it by [`name`](RuleSource::name).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RuleSource {
    /// Built in, see [`seed_rules`](crate::seed_rules).
    Seed,
    /// Learned from a correction, or written by the user.
    User,
}

impl RuleSource {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Seed => "SEED",
            Self::User => "USER",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        [Self::Seed, Self::User]
            .into_iter()
            .find(|source| source.name() == name)
    }
}

/// Maps a transaction whose text contains `keyword` to a category.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoryRule {
    pub keyword: String,
    pub category_id: String,
    pub priority: i32,
    pub source: RuleSource,
}

/// One rule whose keyword occurs in a text, with everything its rank depends on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Candidate<'a> {
    pub rule: &'a CategoryRule,
    /// Where the keyword was found, in characters of the folded text.
    pub position: usize,
    /// Whether the caller's category filter admitted the rule.
    pub accepted: bool,
}

struct FoldedRule {
    rule: CategoryRule,
    folded_keyword: String,
}

struct Match<'a> {
    rule: &'a CategoryRule,
    byte_offset: usize,
}

impl Match<'_> {
    /// Highest priority first, then the earliest position (merchant names lead the counterparty),
    /// then the longest keyword (`AMAZON PRIME` beats `AMAZON`).
    fn rank(&self, other: &Self) -> Ordering {
        let key = |found: &Self| {
            let length = found.rule.keyword.chars().count();
            (
                Reverse(found.rule.priority),
                found.byte_offset,
                Reverse(length),
            )
        };
        key(self).cmp(&key(other))
    }
}

pub struct RuleEngine {
    rules: Vec<FoldedRule>,
}

impl RuleEngine {
    pub fn new(rules: impl IntoIterator<Item = CategoryRule>) -> Self {
        let rules = rules
            .into_iter()
            .map(|rule| FoldedRule {
                folded_keyword: fold(&rule.keyword),
                rule,
            })
            .collect();
        Self { rules }
    }

    /// The best rule for `text`; equally ranked rules resolve to the first one.
    ///
    /// `accepts` filters the candidates before the best is picked, so a rejected front-runner falls
    /// through to the next admissible rule: an incoming `AMAZON … Erstattung` resolves to the refund
    /// rule rather than to nothing.
    pub fn best_rule(&self, text: &str, accepts: impl Fn(&str) -> bool) -> Option<&CategoryRule> {
        self.matches(&fold(text))
            .filter(|found| accepts(&found.rule.category_id))
            .min_by(Match::rank)
            .map(|found| found.rule)
    }

    /// [`best_rule`](Self::best_rule) with its working shown: every matching rule in the order the
    /// engine resolves them. The first accepted candidate is the best rule.
    pub fn explain(&self, text: &str, accepts: impl Fn(&str) -> bool) -> Vec<Candidate<'_>> {
        let haystack = fold(text);
        let mut matches: Vec<Match> = self.matches(&haystack).collect();
        matches.sort_by(Match::rank);
        matches
            .into_iter()
            .map(|found| Candidate {
                rule: found.rule,
                position: haystack[..found.byte_offset].chars().count(),
                accepted: accepts(&found.rule.category_id),
            })
            .collect()
    }

    fn matches(&self, haystack: &str) -> impl Iterator<Item = Match<'_>> {
        self.rules.iter().filter_map(
            move |FoldedRule {
                      rule,
                      folded_keyword,
                  }| {
                find_word(haystack, folded_keyword).map(|byte_offset| Match { rule, byte_offset })
            },
        )
    }
}

/// The first occurrence of `needle` that is a word of its own. Plain substring matching would file
/// *Nettobezüge* under the supermarket `NETTO`. Punctuation is a boundary, so `REWE.Markt` matches.
fn find_word(haystack: &str, needle: &str) -> Option<usize> {
    let first_length = needle.chars().next()?.len_utf8();
    let mut from = 0;
    while let Some(found) = haystack[from..].find(needle) {
        let start = from + found;
        let starts_word = !haystack[..start].ends_with(is_letter_or_digit);
        if starts_word && ends_word(&haystack[start + needle.len()..]) {
            return Some(start);
        }
        from = start + first_length;
    }
    None
}

/// Whether a keyword followed by `rest` ends a word. A short continuation is allowed: up to
/// [`MAX_SUFFIX_LETTERS`] letters, then digits. That keeps inflections and store numbers
/// (`Restaurantes`, `McDonalds450`), while `Nettolohn` glues on a whole further word.
fn ends_word(rest: &str) -> bool {
    let after_letters = rest.trim_start_matches(is_letter);
    let letters = rest[..rest.len() - after_letters.len()].chars().count();
    letters <= MAX_SUFFIX_LETTERS
        && !after_letters
            .trim_start_matches(is_digit)
            .starts_with(is_letter_or_digit)
}

/// The keyword of a rule learned from a transaction's counterparty (`REWE.Rene/…` → `REWE`).
///
/// The first word of at least 4 characters is preferred: a shorter one is usually a bank or product
/// prefix (`DKB …`) and would match almost everything. Some merchants really are that short (`KFC`),
/// so 3 characters do when there is nothing longer.
pub fn keyword_for(counterparty: &str) -> String {
    let folded = fold(counterparty);
    let first_word_of = |length: usize| {
        folded
            .split(|character: char| !character.is_ascii_alphanumeric())
            .find(|word| word.len() >= length)
    };
    first_word_of(4)
        .or_else(|| first_word_of(3))
        .unwrap_or_else(|| folded.trim())
        .to_owned()
}
