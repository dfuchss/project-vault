use std::{cmp::Reverse, collections::BTreeSet};

use serde::{Deserialize, Serialize};

use super::TransactionRow;
use crate::{CalendarDate, CalendarMonth, parse_amount, parse_date};

/// Which transactions to show by their category.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CategoryFilter {
    #[default]
    All,
    /// Without a category and without a suggestion.
    Uncategorized,
    /// Without a category but with a suggestion.
    ToReview,
    /// The category with this id.
    Category(String),
}

impl CategoryFilter {
    fn accepts(&self, row: &TransactionRow) -> bool {
        match self {
            Self::All => true,
            Self::Uncategorized => is_pending(row) && row.suggested_category_id.is_none(),
            Self::ToReview => is_reviewable(row),
            Self::Category(id) => row.category_id.as_ref() == Some(id),
        }
    }

    /// The filter to go on with: "to review" is only offered while something is reviewable, so
    /// without that it falls back to the uncategorized transactions.
    #[must_use]
    pub fn or_uncategorized(self, reviewable: bool) -> Self {
        if self == Self::ToReview && !reviewable {
            Self::Uncategorized
        } else {
            self
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SortOrder {
    #[default]
    NewestFirst,
    OldestFirst,
    /// The biggest credit first, the biggest debit last.
    HighestAmount,
    LowestAmount,
}

impl SortOrder {
    pub const ALL: [Self; 4] = [
        Self::NewestFirst,
        Self::OldestFirst,
        Self::HighestAmount,
        Self::LowestAmount,
    ];
}

/// What a list of transactions is narrowed down to. The bounds are kept as typed; one that cannot
/// be read is no bound.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListFilter {
    /// Searched in the counterparty and the purpose, ignoring case.
    pub search: String,
    pub category: CategoryFilter,
    pub month: Option<CalendarMonth>,
    pub sort: SortOrder,
    pub min_amount: String,
    pub max_amount: String,
    pub from_date: String,
    pub to_date: String,
}

impl ListFilter {
    /// Whether an amount or a date bound is typed in.
    pub fn has_range(&self) -> bool {
        [
            &self.min_amount,
            &self.max_amount,
            &self.from_date,
            &self.to_date,
        ]
        .iter()
        .any(|bound| !bound.trim().is_empty())
    }

    pub fn clear_range(&mut self) {
        self.min_amount.clear();
        self.max_amount.clear();
        self.from_date.clear();
        self.to_date.clear();
    }

    /// Whether every transaction is shown, whatever the category and the order.
    pub fn is_unrestricted(&self) -> bool {
        self.search.trim().is_empty() && self.month.is_none() && !self.has_range()
    }

    /// The indices of the matching rows in the order to show them.
    pub fn apply(&self, rows: &[TransactionRow]) -> Vec<usize> {
        let matcher = Matcher::new(self);
        let mut indices: Vec<usize> = (0..rows.len())
            .filter(|&index| matcher.accepts(&rows[index]))
            .collect();
        // The id makes the order of equal rows stable.
        let date = |index: usize| rows[index].booking_date;
        let amount = |index: usize| rows[index].amount_cents;
        let id = |index: usize| rows[index].id.as_str();
        match self.sort {
            SortOrder::NewestFirst => {
                indices.sort_by(|&a, &b| (Reverse(date(a)), id(a)).cmp(&(Reverse(date(b)), id(b))));
            }
            SortOrder::OldestFirst => {
                indices.sort_by(|&a, &b| (date(a), id(a)).cmp(&(date(b), id(b))));
            }
            SortOrder::HighestAmount => {
                indices.sort_by(|&a, &b| {
                    (Reverse(amount(a)), id(a)).cmp(&(Reverse(amount(b)), id(b)))
                });
            }
            SortOrder::LowestAmount => {
                indices.sort_by(|&a, &b| (amount(a), id(a)).cmp(&(amount(b), id(b))));
            }
        }
        indices
    }
}

/// A [`ListFilter`] with its texts read once.
struct Matcher<'a> {
    filter: &'a ListFilter,
    /// Empty if nothing is searched.
    needle: Vec<char>,
    min_cents: Option<i64>,
    max_cents: Option<i64>,
    from: Option<CalendarDate>,
    to: Option<CalendarDate>,
}

impl<'a> Matcher<'a> {
    fn new(filter: &'a ListFilter) -> Self {
        let is_blank = filter.search.trim().is_empty();
        Self {
            filter,
            needle: if is_blank {
                Vec::new()
            } else {
                filter.search.chars().map(fold_case).collect()
            },
            min_cents: parse_amount(&filter.min_amount),
            max_cents: parse_amount(&filter.max_amount),
            from: parse_date(&filter.from_date),
            to: parse_date(&filter.to_date),
        }
    }

    fn accepts(&self, row: &TransactionRow) -> bool {
        let date = row.booking_date;
        // The bounds ignore the sign: "200 to 500" means expenses as well as income.
        let size = row.amount_cents.saturating_abs();
        self.filter
            .month
            .is_none_or(|month| date.calendar_month() == month)
            && self.from.is_none_or(|from| date >= from)
            && self.to.is_none_or(|to| date <= to)
            && self.min_cents.is_none_or(|min| size >= min)
            && self.max_cents.is_none_or(|max| size <= max)
            && self.filter.category.accepts(row)
            && self.is_found_in(row)
    }

    fn is_found_in(&self, row: &TransactionRow) -> bool {
        self.needle.is_empty()
            || row
                .counterparty
                .as_deref()
                .is_some_and(|text| self.is_in(text))
            || self.is_in(&row.purpose)
    }

    fn is_in(&self, text: &str) -> bool {
        let folded: Vec<char> = text.chars().map(fold_case).collect();
        folded
            .windows(self.needle.len())
            .any(|window| window == self.needle)
    }
}

/// Maps the upper- and lower-case form of a character to one value. Characters whose other form
/// has several letters (ß) only equal themselves.
fn fold_case(character: char) -> char {
    if character.is_ascii() {
        return character.to_ascii_lowercase();
    }
    let upper = only(character.to_uppercase()).unwrap_or(character);
    only(upper.to_lowercase()).unwrap_or(upper)
}

fn only(mut characters: impl Iterator<Item = char>) -> Option<char> {
    let first = characters.next();
    first.filter(|_| characters.next().is_none())
}

/// How many transactions have no category, with or without a suggestion.
pub fn pending_count(rows: &[TransactionRow]) -> usize {
    rows.iter().filter(|row| is_pending(row)).count()
}

/// Whether any suggestion waits for the user, that is, whether to offer "to review".
pub fn has_reviewable(rows: &[TransactionRow]) -> bool {
    rows.iter().any(is_reviewable)
}

/// What the review inbox opens on: the uncategorized transactions, or the suggestions if nothing
/// else is left.
pub fn initial_review_filter(rows: &[TransactionRow]) -> CategoryFilter {
    if rows
        .iter()
        .any(|row| CategoryFilter::Uncategorized.accepts(row))
    {
        CategoryFilter::Uncategorized
    } else if has_reviewable(rows) {
        CategoryFilter::ToReview
    } else {
        CategoryFilter::All
    }
}

/// The months with transactions, newest first.
pub fn months_of(rows: &[TransactionRow]) -> Vec<CalendarMonth> {
    let months: BTreeSet<CalendarMonth> = rows
        .iter()
        .map(|row| row.booking_date.calendar_month())
        .collect();
    months.into_iter().rev().collect()
}

fn is_pending(row: &TransactionRow) -> bool {
    row.category_id.is_none()
}

fn is_reviewable(row: &TransactionRow) -> bool {
    is_pending(row) && row.suggested_category_id.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: &str, date: &str, amount_cents: i64) -> TransactionRow {
        TransactionRow {
            id: id.to_owned(),
            account_id: "account".to_owned(),
            booking_date: date.parse().unwrap(),
            value_date: None,
            amount_cents,
            counterparty: None,
            purpose: String::new(),
            booking_type: None,
            category_id: None,
            suggested_category_id: None,
        }
    }

    fn sample() -> Vec<TransactionRow> {
        vec![
            TransactionRow {
                counterparty: Some("REWE Markt".to_owned()),
                ..row("a", "2026-05-04", -2500)
            },
            TransactionRow {
                purpose: "Gehalt Juni".to_owned(),
                category_id: Some("cat-salary".to_owned()),
                ..row("b", "2026-06-01", 180_000)
            },
            TransactionRow {
                counterparty: Some("Möbelhaus".to_owned()),
                suggested_category_id: Some("cat-home".to_owned()),
                ..row("c", "2026-06-14", -12_000)
            },
            TransactionRow {
                purpose: "Bäckerei".to_owned(),
                ..row("d", "2026-06-28", -500)
            },
        ]
    }

    fn shown(change: impl FnOnce(&mut ListFilter)) -> String {
        let mut filter = ListFilter::default();
        change(&mut filter);
        let rows = sample();
        filter
            .apply(&rows)
            .into_iter()
            .map(|index| rows[index].id.as_str())
            .collect()
    }

    fn by_category(category: CategoryFilter) -> String {
        shown(|filter| filter.category = category)
    }

    fn by_search(search: &str) -> String {
        shown(|filter| search.clone_into(&mut filter.search))
    }

    #[test]
    fn the_category_filters_are_disjoint() {
        assert_eq!(by_category(CategoryFilter::All), "dcba");
        assert_eq!(by_category(CategoryFilter::Uncategorized), "da");
        assert_eq!(by_category(CategoryFilter::ToReview), "c");
        let salary = CategoryFilter::Category("cat-salary".to_owned());
        assert_eq!(by_category(salary), "b");
    }

    #[test]
    fn the_review_filter_disappears_with_the_last_suggestion() {
        use CategoryFilter::{All, Category, ToReview, Uncategorized};
        let mut rows = sample();
        assert!(has_reviewable(&rows));
        assert_eq!(ToReview.or_uncategorized(true), ToReview);
        rows[2].suggested_category_id = None;
        assert!(!has_reviewable(&rows));
        assert_eq!(ToReview.or_uncategorized(false), Uncategorized);
        for other in [All, Uncategorized, Category("cat-salary".to_owned())] {
            assert_eq!(other.clone().or_uncategorized(false), other);
        }
    }

    #[test]
    fn the_inbox_opens_on_what_the_badge_counts() {
        let mut rows = sample();
        assert_eq!(pending_count(&rows), 3);
        assert_eq!(initial_review_filter(&rows), CategoryFilter::Uncategorized);
        rows.retain(|row| row.suggested_category_id.is_some() || row.category_id.is_some());
        assert_eq!(initial_review_filter(&rows), CategoryFilter::ToReview);
        rows.retain(|row| row.category_id.is_some());
        assert_eq!(initial_review_filter(&rows), CategoryFilter::All);
    }

    #[test]
    fn search_ignores_case_in_counterparty_and_purpose() {
        assert_eq!(by_search("rewe"), "a");
        assert_eq!(by_search("BÄCK"), "d");
        assert_eq!(by_search("  "), "dcba");
        assert_eq!(by_search("e m"), "a");
        assert_eq!(by_search("nichts"), "");
    }

    #[test]
    fn amount_bounds_ignore_the_sign() {
        let between = |min: &str, max: &str| {
            shown(|filter| {
                min.clone_into(&mut filter.min_amount);
                max.clone_into(&mut filter.max_amount);
            })
        };
        assert_eq!(between("25", "120,00"), "ca");
        assert_eq!(between("1.000,00", ""), "b");
        assert_eq!(between("abc", ""), "dcba");
    }

    #[test]
    fn dates_and_months_bound_the_booking_date() {
        let between = |from: &str, to: &str| {
            shown(|filter| {
                from.clone_into(&mut filter.from_date);
                to.clone_into(&mut filter.to_date);
            })
        };
        assert_eq!(between("10.06.2026", ""), "dc");
        assert_eq!(between("2026-06-01", "14.06.2026"), "cb");
        assert_eq!(between("14.06.", ""), "dcba");
        let june = CalendarMonth::new(2026, 6);
        assert_eq!(shown(|filter| filter.month = june), "dcb");
    }

    #[test]
    fn amounts_sort_with_their_sign_and_dates_by_time() {
        let sorted = |sort| shown(|filter| filter.sort = sort);
        assert_eq!(sorted(SortOrder::HighestAmount), "bdac");
        assert_eq!(sorted(SortOrder::LowestAmount), "cadb");
        assert_eq!(sorted(SortOrder::OldestFirst), "abcd");
    }

    #[test]
    fn clearing_the_range_keeps_the_other_filters() {
        let mut filter = ListFilter {
            search: "x".to_owned(),
            to_date: "2026".to_owned(),
            ..ListFilter::default()
        };
        assert!(filter.has_range());
        filter.clear_range();
        assert!(!filter.has_range());
        assert!(!filter.is_unrestricted());
    }

    #[test]
    fn months_are_listed_once_and_newest_first() {
        let months: Vec<String> = months_of(&sample())
            .iter()
            .map(ToString::to_string)
            .collect();
        assert_eq!(months, ["2026-06", "2026-05"]);
    }
}
