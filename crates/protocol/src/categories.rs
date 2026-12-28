use serde::{Deserialize, Serialize};

use crate::{CategoryKind, category_allowed_for_amount};

/// The shortest keyword a rule may have.
pub const MIN_KEYWORD_LENGTH: usize = 2;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CategoryView {
    pub id: String,
    pub name: String,
    pub kind: CategoryKind,
    /// `#RRGGBB`.
    pub color: Option<String>,
    /// Disabled categories are neither offered nor suggested.
    pub enabled: bool,
}

/// An entry of the category manager.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManagedCategory {
    pub category: CategoryView,
    /// How many transactions have it.
    pub transaction_count: usize,
    /// The keywords of its rules.
    pub keywords: Vec<String>,
    /// Whether the user may edit and delete it.
    pub is_own: bool,
    pub can_be_disabled: bool,
}

/// A category to add or to rewrite.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CategoryInput {
    pub name: String,
    /// Cannot be changed later.
    pub kind: CategoryKind,
    pub color: String,
    /// See [`parse_keywords`].
    pub keywords: Vec<String>,
}

/// Splits typed keywords at commas and line ends. Drops repeated ones and those that are too short.
pub fn parse_keywords(text: &str) -> Vec<String> {
    let mut keywords: Vec<String> = Vec::new();
    for keyword in text.split([',', '\n']).map(str::trim) {
        if is_valid_keyword(keyword) && !keywords.iter().any(|known| known == keyword) {
            keywords.push(keyword.to_owned());
        }
    }
    keywords
}

/// Whether a typed keyword is long enough for a rule.
pub fn is_valid_keyword(keyword: &str) -> bool {
    keyword.trim().chars().count() >= MIN_KEYWORD_LENGTH
}

/// The categories to offer for one or several transactions: enabled ones whose kind fits the sign
/// of every amount. For a mix of credits and debits these are the transfers.
pub fn assignable_categories<'a>(
    categories: &'a [CategoryView],
    amounts_cents: &[i64],
) -> Vec<&'a CategoryView> {
    categories
        .iter()
        .filter(|category| category.enabled)
        .filter(|category| {
            amounts_cents
                .iter()
                .all(|&amount| category_allowed_for_amount(amount, category.kind))
        })
        .collect()
}

/// Whether there is both incoming and outgoing money, which shortens [`assignable_categories`].
pub fn is_mixed_sign(amounts_cents: &[i64]) -> bool {
    amounts_cents.iter().any(|&amount| amount > 0) && amounts_cents.iter().any(|&amount| amount < 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn categories() -> Vec<CategoryView> {
        let category = |kind: CategoryKind, enabled| CategoryView {
            id: format!("{}-{enabled}", kind.name()),
            name: String::new(),
            kind,
            color: None,
            enabled,
        };
        CategoryKind::ALL
            .iter()
            .flat_map(|&kind| [category(kind, true), category(kind, false)])
            .collect()
    }

    fn offered(amounts_cents: &[i64]) -> Vec<CategoryKind> {
        assignable_categories(&categories(), amounts_cents)
            .iter()
            .map(|category| category.kind)
            .collect()
    }

    #[test]
    fn a_selection_gets_the_categories_that_fit_every_row() {
        use CategoryKind::{Expense, Income, Transfer};
        assert_eq!(offered(&[-1160, -400]), [Expense, Transfer]);
        assert_eq!(offered(&[2500, 100]), [Income, Transfer]);
        assert_eq!(offered(&[-1160, 2500]), [Transfer]);
        assert_eq!(offered(&[0]), CategoryKind::ALL);
        assert_eq!(offered(&[]), CategoryKind::ALL);
    }

    #[test]
    fn mixed_signs_are_noticed() {
        assert!(is_mixed_sign(&[-1160, 2500]));
        assert!(!is_mixed_sign(&[-1160, -400, 0]));
        assert!(!is_mixed_sign(&[2500, 100]));
    }

    #[test]
    fn keywords_are_split_and_trimmed() {
        assert_eq!(
            parse_keywords(" REWE, Bäckerei Muster\nx,, dm ,REWE"),
            ["REWE", "Bäckerei Muster", "dm"]
        );
    }
}
