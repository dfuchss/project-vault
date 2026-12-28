//! Categories the user picks. A correction may teach a rule, but never without asking.

use vault_classification::{CategoryRule, RuleEngine, fold, keyword_for};
use vault_protocol::{CorrectionOutcome, MIN_KEYWORD_LENGTH, USER_RULE_PRIORITY};
use vault_store::{CategorySource, NewRule, RuleSource, Transaction, Vault};

use crate::{
    Engine, EngineResult,
    catalog::{Catalog, text_of},
    error::StepResult,
    lookup::{assignable_category, transaction},
    rerun::is_manual,
};

/// The shortest keyword to derive from a transaction.
const MIN_DERIVED_LENGTH: usize = 3;

impl Engine {
    /// Sets the category of one transaction, unless others look alike: then nothing changes, and
    /// the user decides between [`apply_to_one`](Self::apply_to_one) and
    /// [`apply_and_learn`](Self::apply_and_learn). Accepting a suggestion works the same way.
    pub fn propose_category(
        &self,
        transaction_id: &str,
        category_id: &str,
    ) -> EngineResult<CorrectionOutcome> {
        self.write(|vault| {
            let corrected = checked_transaction(vault, transaction_id, category_id)?;
            if let Some(keyword) = learned_keyword(&corrected) {
                let other_matches = count_others(vault, &corrected, category_id, &keyword)?;
                if other_matches > 0 {
                    return Ok(CorrectionOutcome::NeedsConfirmation {
                        keyword,
                        other_matches,
                    });
                }
            }
            set_manually(vault, transaction_id, category_id)?;
            Ok(CorrectionOutcome::Applied)
        })
    }

    /// Sets the category of this transaction only.
    pub fn apply_to_one(&self, transaction_id: &str, category_id: &str) -> EngineResult<()> {
        self.write(|vault| {
            checked_transaction(vault, transaction_id, category_id)?;
            set_manually(vault, transaction_id, category_id)
        })
    }

    /// Sets the category of this transaction, remembers the keyword as a rule and applies that to
    /// the account at once. Transactions the user categorized stay as they are. Without a usable
    /// `keyword`, the one of the transaction is taken.
    pub fn apply_and_learn(
        &self,
        transaction_id: &str,
        category_id: &str,
        keyword: Option<&str>,
    ) -> EngineResult<()> {
        self.write(|vault| {
            let corrected = checked_transaction(vault, transaction_id, category_id)?;
            set_manually(vault, transaction_id, category_id)?;
            let typed = keyword
                .map(str::trim)
                .filter(|keyword| keyword.chars().count() >= MIN_KEYWORD_LENGTH)
                .map(fold);
            let Some(learned) = typed.or_else(|| learned_keyword(&corrected)) else {
                return Ok(());
            };
            vault.delete_user_rules_by_keyword(&learned)?;
            vault.add_rule(&NewRule {
                keyword: &learned,
                category_id,
                priority: USER_RULE_PRIORITY,
                source: RuleSource::User,
            })?;
            for other in similar_transactions(vault, &corrected, category_id, &learned)? {
                let source = Some(CategorySource::UserRule);
                vault.set_transaction_category(&other.id, Some(category_id), source)?;
                vault.clear_suggestion(&other.id)?;
            }
            Ok(())
        })
    }

    /// How many other transactions [`apply_and_learn`](Self::apply_and_learn) would change with
    /// this keyword.
    pub fn count_keyword_matches(
        &self,
        transaction_id: &str,
        category_id: &str,
        keyword: &str,
    ) -> EngineResult<usize> {
        let keyword = keyword.trim();
        if keyword.is_empty() {
            return Ok(0);
        }
        self.read(|vault| {
            let corrected = transaction(vault, transaction_id)?;
            count_others(vault, &corrected, category_id, keyword)
        })
    }

    /// Drops a suggestion; the transaction stays without a category.
    pub fn dismiss_suggestion(&self, transaction_id: &str) -> EngineResult<()> {
        self.write(|vault| Ok(vault.clear_suggestion(transaction_id)?))
    }
}

/// The transaction to correct, if the category may be given to it.
fn checked_transaction(
    vault: &Vault,
    transaction_id: &str,
    category_id: &str,
) -> StepResult<Transaction> {
    let corrected = transaction(vault, transaction_id)?;
    assignable_category(vault, category_id, &[corrected.amount_cents])?;
    Ok(corrected)
}

/// Marks the category as the user's choice, which no automatic step changes.
pub(crate) fn set_manually(
    vault: &Vault,
    transaction_id: &str,
    category_id: &str,
) -> StepResult<()> {
    let source = Some(CategorySource::Manual);
    vault.set_transaction_category(transaction_id, Some(category_id), source)?;
    Ok(vault.clear_suggestion(transaction_id)?)
}

fn count_others(
    vault: &Vault,
    corrected: &Transaction,
    category_id: &str,
    keyword: &str,
) -> StepResult<usize> {
    let similar = similar_transactions(vault, corrected, category_id, keyword)?;
    let is_change = |other: &&Transaction| other.category_id.as_deref() != Some(category_id);
    Ok(similar.iter().filter(is_change).count())
}

/// The other transactions of the account that a rule for `keyword` would reach. It matches like
/// the rule will later on. The sign must fit too: teaching "Amazon is shopping" from a purchase
/// must not relabel the refunds.
fn similar_transactions(
    vault: &Vault,
    corrected: &Transaction,
    category_id: &str,
    keyword: &str,
) -> StepResult<Vec<Transaction>> {
    let catalog = Catalog::read(vault)?;
    let rule = RuleEngine::new([CategoryRule {
        keyword: keyword.to_owned(),
        category_id: category_id.to_owned(),
        priority: USER_RULE_PRIORITY,
        source: RuleSource::User,
    }]);
    let mut transactions = vault.transactions(&corrected.account_id)?;
    transactions.retain(|other| {
        other.id != corrected.id
            && !is_manual(other)
            && catalog.fits_amount(category_id, other.amount_cents)
            && rule.best_rule(&text_of(other), |_| true).is_some()
    });
    Ok(transactions)
}

/// The keyword a correction would teach: the merchant from the counterparty, else from the
/// purpose. There a word needs a letter, because a booking number never names a merchant.
fn learned_keyword(transaction: &Transaction) -> Option<String> {
    let merchant = transaction
        .counterparty
        .as_deref()
        .map(keyword_for)
        .filter(|keyword| keyword.chars().count() >= MIN_DERIVED_LENGTH);
    merchant.or_else(|| {
        fold(&transaction.purpose)
            .split(|character: char| !character.is_ascii_alphanumeric())
            .find(|word| {
                word.len() >= MIN_DERIVED_LENGTH
                    && word.bytes().any(|byte| byte.is_ascii_alphabetic())
            })
            .map(str::to_owned)
    })
}
