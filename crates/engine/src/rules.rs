use std::collections::HashMap;

use vault_classification::{RuleEngine, seed_rules};
use vault_protocol::{
    BuiltInRule, CommandError, Item, RuleInput, RuleView, RulesView, WinningRule,
};
use vault_store::{CategoryRule, NewRule, RuleSource, Vault};

use crate::{
    Engine, EngineResult,
    catalog::{Catalog, text_of},
    error::StepResult,
    lookup::{category, keyword},
    seeding::{ensure_seeded, rule_key},
};

impl Engine {
    /// Every rule with the number of transactions that contain its keyword.
    pub fn rules_view(&self) -> EngineResult<RulesView> {
        let (rules, texts, suppressed) = self.read(|vault| {
            let mut texts = Vec::new();
            for account in vault.accounts()? {
                texts.extend(vault.transactions(&account.id)?.iter().map(text_of));
            }
            Ok((vault.category_rules()?, texts, vault.suppressed_rules()?))
        })?;
        let counts = match_counts(&rules, &texts);
        let rules = rules
            .into_iter()
            .map(|rule| RuleView {
                match_count: counts.get(&rule.id).copied().unwrap_or_default(),
                id: rule.id,
                keyword: rule.keyword,
                category_id: rule.category_id,
                priority: rule.priority,
                source: rule.source,
            })
            .collect();
        let removed_built_ins = seed_rules()
            .into_iter()
            .filter(|rule| suppressed.contains(&rule_key(&rule.keyword, &rule.category_id)))
            .map(|rule| BuiltInRule {
                keyword: rule.keyword,
                category_id: rule.category_id,
            })
            .collect();
        Ok(RulesView {
            rules,
            removed_built_ins,
        })
    }

    pub fn add_rule(&self, rule: &RuleInput) -> EngineResult<()> {
        self.write(|vault| {
            vault.add_rule(&user_rule(vault, rule)?)?;
            Ok(())
        })
    }

    /// Rewrites a rule. A built-in one becomes a rule of the user, and the original counts as
    /// removed.
    pub fn update_rule(&self, rule_id: &str, rule: &RuleInput) -> EngineResult<()> {
        self.write(|vault| {
            suppress_if_built_in(vault, &stored_rule(vault, rule_id)?)?;
            vault.update_rule(rule_id, &user_rule(vault, rule)?)?;
            Ok(())
        })
    }

    /// Deletes a rule for good, a built-in one as well.
    pub fn delete_rule(&self, rule_id: &str) -> EngineResult<()> {
        self.write(|vault| {
            suppress_if_built_in(vault, &stored_rule(vault, rule_id)?)?;
            vault.delete_rule(rule_id)?;
            Ok(())
        })
    }

    /// Brings a removed built-in rule back.
    pub fn restore_rule(&self, rule: &BuiltInRule) -> EngineResult<()> {
        self.write(|vault| {
            vault.unsuppress_rule(&rule.keyword.to_uppercase(), &rule.category_id)?;
            ensure_seeded(vault)
        })
    }

    /// The rule that decides for a sample text, whatever the amount.
    pub fn test_rule(&self, text: &str) -> EngineResult<Option<WinningRule>> {
        let rules = self.read(|vault| Ok(Catalog::read(vault)?.active_rules()))?;
        Ok(rules.best_rule(text, |_| true).map(|rule| WinningRule {
            keyword: rule.keyword.clone(),
            category_id: rule.category_id.clone(),
            source: rule.source,
        }))
    }
}

/// How many texts contain the keyword of each rule, by the id of the rule.
fn match_counts(rules: &[CategoryRule], texts: &[String]) -> HashMap<String, usize> {
    // Carrying the rule id in place of the category lets one engine count for all rules, so each
    // text is normalised once.
    let engine = RuleEngine::new(rules.iter().map(|rule| vault_classification::CategoryRule {
        keyword: rule.keyword.clone(),
        category_id: rule.id.clone(),
        priority: rule.priority,
        source: rule.source,
    }));
    let mut counts: HashMap<String, usize> = HashMap::new();
    for text in texts {
        for candidate in engine.explain(text, |_| true) {
            *counts
                .entry(candidate.rule.category_id.clone())
                .or_default() += 1;
        }
    }
    counts
}

fn stored_rule(vault: &Vault, id: &str) -> StepResult<CategoryRule> {
    let rules = vault.category_rules()?;
    let missing = CommandError::Missing { item: Item::Rule };
    Ok(rules
        .into_iter()
        .find(|rule| rule.id == id)
        .ok_or(missing)?)
}

fn user_rule<'a>(vault: &Vault, rule: &'a RuleInput) -> StepResult<NewRule<'a>> {
    category(vault, &rule.category_id)?;
    Ok(NewRule {
        keyword: keyword(&rule.keyword)?,
        category_id: &rule.category_id,
        priority: rule.priority,
        source: RuleSource::User,
    })
}

/// Remembers that the user removed a built-in rule, or the next seeding would bring it back.
fn suppress_if_built_in(vault: &Vault, rule: &CategoryRule) -> StepResult<()> {
    if rule.source == RuleSource::Seed {
        vault.suppress_rule(&rule.keyword, &rule.category_id)?;
    }
    Ok(())
}
