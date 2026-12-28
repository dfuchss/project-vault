use std::collections::HashSet;

use crate::{
    RuleSource, StoreError, Vault,
    column::read_name,
    vault::{new_id, now},
};

/// A stored keyword rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoryRule {
    pub id: String,
    pub keyword: String,
    pub category_id: String,
    pub priority: i32,
    pub source: RuleSource,
    pub created_at: i64,
}

/// The content of a rule to add or to rewrite.
#[derive(Debug, Clone, Copy)]
pub struct NewRule<'a> {
    pub keyword: &'a str,
    pub category_id: &'a str,
    pub priority: i32,
    pub source: RuleSource,
}

impl Vault {
    /// Every rule, highest priority first.
    pub fn category_rules(&self) -> Result<Vec<CategoryRule>, StoreError> {
        self.query(
            "SELECT * FROM categoryRule ORDER BY priority DESC, rowid",
            [],
            |row| {
                Ok(CategoryRule {
                    id: row.get("id")?,
                    keyword: row.get("keyword")?,
                    category_id: row.get("categoryId")?,
                    priority: row.get("priority")?,
                    source: read_name(row, "source", RuleSource::from_name)?,
                    created_at: row.get("createdAt")?,
                })
            },
        )
    }

    /// Adds a rule and returns its id.
    pub fn add_rule(&self, rule: &NewRule<'_>) -> Result<String, StoreError> {
        let id = new_id();
        self.execute(
            "INSERT INTO categoryRule(id, keyword, categoryId, priority, source, createdAt)
             VALUES (?, ?, ?, ?, ?, ?)",
            (
                &id,
                rule.keyword,
                rule.category_id,
                rule.priority,
                rule.source.name(),
                now(),
            ),
        )?;
        Ok(id)
    }

    /// Rewrites a rule. An edited built-in rule must become a [`RuleSource::User`] rule, or the
    /// next seeding removes it.
    pub fn update_rule(&self, id: &str, rule: &NewRule<'_>) -> Result<(), StoreError> {
        self.execute(
            "UPDATE categoryRule SET keyword = ?, categoryId = ?, priority = ?, source = ? WHERE id = ?",
            (rule.keyword, rule.category_id, rule.priority, rule.source.name(), id),
        )?;
        Ok(())
    }

    pub fn delete_rule(&self, id: &str) -> Result<(), StoreError> {
        self.execute("DELETE FROM categoryRule WHERE id = ?", [id])?;
        Ok(())
    }

    pub fn delete_user_rules_by_keyword(&self, keyword: &str) -> Result<(), StoreError> {
        self.execute(
            "DELETE FROM categoryRule WHERE keyword = ? AND source = 'USER'",
            [keyword],
        )?;
        Ok(())
    }

    pub fn delete_rules_by_category(&self, category_id: &str) -> Result<(), StoreError> {
        self.execute(
            "DELETE FROM categoryRule WHERE categoryId = ?",
            [category_id],
        )?;
        Ok(())
    }

    /// The built-in rules the user removed, as upper-case keyword and category id. Seeding must
    /// not bring them back.
    pub fn suppressed_rules(&self) -> Result<HashSet<(String, String)>, StoreError> {
        let rules = self.query(
            "SELECT keyword, categoryId FROM ruleSuppression",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        Ok(rules.into_iter().collect())
    }

    pub fn suppress_rule(&self, keyword: &str, category_id: &str) -> Result<(), StoreError> {
        self.execute(
            "INSERT OR REPLACE INTO ruleSuppression(keyword, categoryId, createdAt) VALUES (?, ?, ?)",
            (keyword.to_uppercase(), category_id, now()),
        )?;
        Ok(())
    }

    pub fn unsuppress_rule(&self, keyword: &str, category_id: &str) -> Result<(), StoreError> {
        self.execute(
            "DELETE FROM ruleSuppression WHERE keyword = ? AND categoryId = ?",
            (keyword.to_uppercase(), category_id),
        )?;
        Ok(())
    }
}
