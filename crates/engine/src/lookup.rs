//! Finding what a command refers to by its id, and checking its input.

use vault_protocol::{
    CommandError, InputField, Item, category_allowed_for_amount, is_valid_keyword,
};
use vault_store::{Account, Category, Transaction, Vault};

use crate::error::StepResult;

fn found<T>(value: Option<T>, item: Item) -> StepResult<T> {
    Ok(value.ok_or(CommandError::Missing { item })?)
}

pub(crate) fn account(vault: &Vault, id: &str) -> StepResult<Account> {
    found(vault.account(id)?, Item::Account)
}

pub(crate) fn transaction(vault: &Vault, id: &str) -> StepResult<Transaction> {
    found(vault.transaction(id)?, Item::Transaction)
}

pub(crate) fn category(vault: &Vault, id: &str) -> StepResult<Category> {
    let categories = vault.categories()?;
    let category = categories.into_iter().find(|category| category.id == id);
    found(category, Item::Category)
}

/// A category that the user may give to transactions of these amounts.
pub(crate) fn assignable_category(
    vault: &Vault,
    id: &str,
    amounts_cents: &[i64],
) -> StepResult<Category> {
    let category = category(vault, id)?;
    let fits = amounts_cents
        .iter()
        .all(|&amount| category_allowed_for_amount(amount, category.kind));
    if !category.enabled || !fits {
        return Err(CommandError::CategoryNotAllowed.into());
    }
    Ok(category)
}

/// The accounts of a profile, by name; without one, all.
pub(crate) fn accounts_of(vault: &Vault, profile_id: Option<&str>) -> StepResult<Vec<Account>> {
    Ok(match profile_id {
        Some(profile_id) => vault.accounts_for_profile(profile_id)?,
        None => vault.accounts()?,
    })
}

/// Trims a name, which must not be blank.
pub(crate) fn name(text: &str) -> Result<&str, CommandError> {
    let field = InputField::Name;
    Some(text.trim())
        .filter(|name| !name.is_empty())
        .ok_or(CommandError::InvalidInput { field })
}

/// Trims the keyword of a rule, which must not be too short.
pub(crate) fn keyword(text: &str) -> Result<&str, CommandError> {
    let field = InputField::Keyword;
    Some(text.trim())
        .filter(|keyword| is_valid_keyword(keyword))
        .ok_or(CommandError::InvalidInput { field })
}
