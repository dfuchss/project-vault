use vault_classification::fold;
use vault_protocol::AccountType;
use vault_store::{Account, CategorySource, RuleSource, Vault};

use crate::{
    catalog::{Catalog, INCOME_CATEGORY_ID, TRANSFERS_CATEGORY_ID, text_of},
    error::StepResult,
};

/// The category that the type of an account decides, before any rule is asked. Money on a savings
/// account moves between the user's own accounts. Credited interest is income, but the tax withheld
/// on it has the same text with a negative amount and is not.
pub(crate) fn account_default(
    account_type: AccountType,
    text: &str,
    amount_cents: i64,
) -> Option<&'static str> {
    if account_type != AccountType::Tagesgeld {
        return None;
    }
    let is_interest = amount_cents > 0 && fold(text).contains("ZINS");
    Some(if is_interest {
        INCOME_CATEGORY_ID
    } else {
        TRANSFERS_CATEGORY_ID
    })
}

pub(crate) const fn category_source(rule: RuleSource) -> CategorySource {
    match rule {
        RuleSource::Seed => CategorySource::SeedRule,
        RuleSource::User => CategorySource::UserRule,
    }
}

/// Gives each transaction without a category the one its account type or a rule decides, and
/// returns how many got one.
pub(crate) fn commit_rules(vault: &Vault, account: &Account) -> StepResult<usize> {
    let catalog = Catalog::read(vault)?;
    let rules = catalog.active_rules();
    let mut committed = 0;
    for transaction in vault.transactions(&account.id)? {
        if transaction.category_id.is_some() {
            continue;
        }
        let text = text_of(&transaction);
        let amount = transaction.amount_cents;
        let default = account_default(account.account_type, &text, amount)
            .map(|category_id| (category_id, CategorySource::SeedRule));
        let decision = default.or_else(|| {
            rules
                .best_rule(&text, |id| catalog.fits_amount(id, amount))
                .map(|rule| (rule.category_id.as_str(), category_source(rule.source)))
        });
        if let Some((category_id, source)) = decision {
            vault.set_transaction_category(&transaction.id, Some(category_id), Some(source))?;
            committed += 1;
        }
    }
    Ok(committed)
}
