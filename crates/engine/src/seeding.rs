use std::collections::HashSet;

use vault_classification::{CategoryRule, SEED_CATEGORIES, seed_rules};
use vault_store::{NewCategory, NewRule, RuleSource, Vault};

use crate::error::StepResult;

/// The upper-case keyword and the category of a rule, which identify a built-in one.
type RuleKey = (String, String);

pub(crate) fn rule_key(keyword: &str, category_id: &str) -> RuleKey {
    (keyword.to_uppercase(), category_id.to_owned())
}

/// Brings the built-in categories and rules of a vault up to date with this app version, so that
/// changed keywords reach existing vaults. Rules and categories of the user stay as they are.
pub(crate) fn ensure_seeded(vault: &Vault) -> StepResult<()> {
    seed_categories(vault)?;
    sync_rules(vault)
}

fn seed_categories(vault: &Vault) -> StepResult<()> {
    let stored = vault.categories()?;
    for seed in SEED_CATEGORIES {
        let color = Some(seed.color);
        match stored.iter().find(|category| category.id == seed.id) {
            None => vault.insert_category(&NewCategory {
                id: seed.id,
                name: seed.name,
                kind: seed.kind,
                color,
                is_system: true,
            })?,
            Some(current)
                if current.is_system
                    && (current.name != seed.name || current.color.as_deref() != color) =>
            {
                vault.update_category_meta(seed.id, seed.name, color)?;
            }
            Some(_) => {}
        }
    }
    Ok(())
}

fn sync_rules(vault: &Vault) -> StepResult<()> {
    let built_in = seed_rules();
    let key = |rule: &CategoryRule| rule_key(&rule.keyword, &rule.category_id);
    let known: HashSet<RuleKey> = built_in.iter().map(key).collect();

    // A rule the user removed must not come back. A record of one that is gone anyway is useless.
    let suppressed = vault.suppressed_rules()?;
    for (keyword, category_id) in suppressed.difference(&known) {
        vault.unsuppress_rule(keyword, category_id)?;
    }

    let stored = vault.category_rules()?;
    let present: HashSet<RuleKey> = stored
        .iter()
        .map(|rule| rule_key(&rule.keyword, &rule.category_id))
        .collect();
    for rule in &built_in {
        let key = key(rule);
        if !present.contains(&key) && !suppressed.contains(&key) {
            vault.add_rule(&NewRule {
                keyword: &rule.keyword,
                category_id: &rule.category_id,
                priority: rule.priority,
                source: rule.source,
            })?;
        }
    }
    for rule in stored {
        let is_known = known.contains(&rule_key(&rule.keyword, &rule.category_id));
        if rule.source == RuleSource::Seed && !is_known {
            vault.delete_rule(&rule.id)?;
        }
    }
    Ok(())
}
