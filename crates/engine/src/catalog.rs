use vault_classification::RuleEngine;
use vault_protocol::category_allowed_for_amount;
use vault_store::{Category, CategoryRule, Transaction, Vault};

use crate::error::StepResult;

pub(crate) const TRANSFERS_CATEGORY_ID: &str = "cat-transfers";
/// The other income: where credits go when their category is disabled.
pub(crate) const INCOME_CATEGORY_ID: &str = "cat-income";
/// The other expenses: where debits go when their category is disabled.
pub(crate) const OTHER_CATEGORY_ID: &str = "cat-other";

/// The categories and rules of a vault, read once for a whole classification.
pub(crate) struct Catalog {
    /// By name.
    pub(crate) categories: Vec<Category>,
    /// Highest priority first.
    pub(crate) rules: Vec<CategoryRule>,
}

impl Catalog {
    pub(crate) fn read(vault: &Vault) -> StepResult<Self> {
        Ok(Self {
            categories: vault.categories()?,
            rules: vault.category_rules()?,
        })
    }

    fn category(&self, id: &str) -> Option<&Category> {
        self.categories.iter().find(|category| category.id == id)
    }

    /// Whether the sign of an amount allows a category. An unknown category is no evidence of a
    /// mismatch.
    pub(crate) fn fits_amount(&self, category_id: &str, amount_cents: i64) -> bool {
        self.category(category_id)
            .is_none_or(|category| category_allowed_for_amount(amount_cents, category.kind))
    }

    pub(crate) fn is_enabled(&self, category_id: &str) -> bool {
        self.category(category_id)
            .is_some_and(|category| category.enabled)
    }

    /// Whether the models may suggest a category. "Other" has nothing but its name to compare with,
    /// which is close to exactly the texts that say nothing.
    pub(crate) fn is_suggestable(&self, category_id: &str) -> bool {
        category_id != OTHER_CATEGORY_ID && self.is_enabled(category_id)
    }

    /// The rules that may decide: those of enabled categories.
    pub(crate) fn active_rules(&self) -> RuleEngine {
        engine_of(
            self.rules
                .iter()
                .filter(|rule| self.is_enabled(&rule.category_id)),
        )
    }

    /// Every rule, to show those of disabled categories too.
    pub(crate) fn all_rules(&self) -> RuleEngine {
        engine_of(&self.rules)
    }
}

fn engine_of<'a>(rules: impl IntoIterator<Item = &'a CategoryRule>) -> RuleEngine {
    RuleEngine::new(
        rules
            .into_iter()
            .map(|rule| vault_classification::CategoryRule {
                keyword: rule.keyword.clone(),
                category_id: rule.category_id.clone(),
                priority: rule.priority,
                source: rule.source,
            }),
    )
}

/// What every classifier reads of a transaction.
pub(crate) fn text_of(transaction: &Transaction) -> String {
    match &transaction.counterparty {
        Some(counterparty) => format!("{counterparty} {}", transaction.purpose),
        None => transaction.purpose.clone(),
    }
}
