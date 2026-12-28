use vault_protocol::{
    CategoryInput, CategoryKind, CommandError, ManagedCategory, USER_RULE_PRIORITY,
};
use vault_store::{Category, NewRule, RuleSource, Vault};

use crate::{
    Engine, EngineResult,
    catalog::{Catalog, INCOME_CATEGORY_ID, OTHER_CATEGORY_ID},
    convert::{category_view, count},
    error::StepResult,
    lookup::{category, keyword, name},
};

impl Engine {
    /// The category manager: income, expenses, transfers; the enabled ones first, then by name.
    pub fn managed_categories(&self) -> EngineResult<Vec<ManagedCategory>> {
        self.read(|vault| {
            let Catalog {
                mut categories,
                rules,
            } = Catalog::read(vault)?;
            categories.sort_by_cached_key(|category| {
                (
                    category.kind,
                    !category.enabled,
                    category.name.to_lowercase(),
                )
            });
            categories
                .into_iter()
                .map(|category| {
                    let of_category = rules.iter().filter(|rule| rule.category_id == category.id);
                    Ok(ManagedCategory {
                        transaction_count: count(vault.category_transaction_count(&category.id)?),
                        keywords: of_category.map(|rule| rule.keyword.clone()).collect(),
                        is_own: !category.is_system,
                        can_be_disabled: can_be_disabled(&category),
                        category: category_view(category),
                    })
                })
                .collect()
        })
    }

    /// Adds a category with its keyword rules and returns its id. The rules apply from the next
    /// import or re-run on.
    pub fn add_category(&self, input: &CategoryInput) -> EngineResult<String> {
        self.write(|vault| {
            let id = vault.add_category(name(&input.name)?, input.kind, &input.color)?;
            add_keyword_rules(vault, &id, &input.keywords)?;
            Ok(id)
        })
    }

    /// Changes the name, the colour and the keyword rules of a category the user added.
    pub fn update_category(&self, category_id: &str, input: &CategoryInput) -> EngineResult<()> {
        self.write(|vault| {
            own_category(vault, category_id)?;
            vault.update_category_meta(category_id, name(&input.name)?, Some(&input.color))?;
            vault.delete_rules_by_category(category_id)?;
            add_keyword_rules(vault, category_id, &input.keywords)
        })
    }

    /// Deletes a category the user added. Its transactions lose their category.
    pub fn delete_category(&self, category_id: &str) -> EngineResult<()> {
        self.write(|vault| {
            own_category(vault, category_id)?;
            Ok(vault.delete_category(category_id)?)
        })
    }

    /// Enables or disables a category. Disabling moves its transactions to the other expenses, and
    /// credits to the other income.
    pub fn set_category_enabled(&self, category_id: &str, enabled: bool) -> EngineResult<()> {
        self.write(|vault| {
            if enabled {
                return Ok(vault.enable_category(category_id)?);
            }
            if !can_be_disabled(&category(vault, category_id)?) {
                return Err(CommandError::CategoryProtected.into());
            }
            Ok(vault.disable_category(category_id, OTHER_CATEGORY_ID, INCOME_CATEGORY_ID)?)
        })
    }
}

fn can_be_disabled(category: &Category) -> bool {
    category.kind == CategoryKind::Expense && category.id != OTHER_CATEGORY_ID
}

fn own_category(vault: &Vault, id: &str) -> StepResult<()> {
    if category(vault, id)?.is_system {
        return Err(CommandError::CategoryProtected.into());
    }
    Ok(())
}

fn add_keyword_rules(vault: &Vault, category_id: &str, keywords: &[String]) -> StepResult<()> {
    for text in keywords {
        vault.add_rule(&NewRule {
            keyword: keyword(text)?,
            category_id,
            priority: USER_RULE_PRIORITY,
            source: RuleSource::User,
        })?;
    }
    Ok(())
}
