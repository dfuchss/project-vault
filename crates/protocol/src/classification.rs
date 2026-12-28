//! The control room of the automatic categorization: rules, models and re-runs.

use serde::{Deserialize, Serialize};

use crate::{ClassificationOutcome, RuleSource};

/// The priority of a rule of the user unless they choose another. Built-in rules have 0.
pub const USER_RULE_PRIORITY: i32 = 100;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RulesView {
    /// Highest priority first.
    pub rules: Vec<RuleView>,
    /// The built-in rules the user removed or changed, to be restored.
    pub removed_built_ins: Vec<BuiltInRule>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleView {
    pub id: String,
    pub keyword: String,
    pub category_id: String,
    pub priority: i32,
    pub source: RuleSource,
    /// How many transactions contain the keyword, whether or not the rule wins there. None if they
    /// were not counted.
    pub match_count: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuiltInRule {
    pub keyword: String,
    pub category_id: String,
}

/// A rule to add or to rewrite.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleInput {
    pub keyword: String,
    pub category_id: String,
    pub priority: i32,
}

/// The rule that wins for a sample text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WinningRule {
    pub keyword: String,
    pub category_id: String,
    pub source: RuleSource,
}

/// Which models make suggestions and how sure they must be. Belongs to the vault.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ClassifierSettings {
    pub statistical_enabled: bool,
    /// The least confidence of a statistical suggestion.
    pub statistical_threshold: f64,
    pub embedding_enabled: bool,
    /// The least lead of an embedding suggestion over the next category.
    pub embedding_margin: f64,
}

impl ClassifierSettings {
    /// What the user can choose for `statistical_threshold`.
    pub const THRESHOLD_RANGE: (f64, f64) = (0.30, 0.95);
    /// What the user can choose for `embedding_margin`.
    pub const MARGIN_RANGE: (f64, f64) = (0.0, 0.15);
}

impl Default for ClassifierSettings {
    fn default() -> Self {
        Self {
            statistical_enabled: true,
            statistical_threshold: 0.65,
            embedding_enabled: true,
            embedding_margin: 0.03,
        }
    }
}

/// How far a re-run reaches. Categories the user picked are never touched.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RerunScope {
    /// Only transactions without a category.
    Uncategorized,
    /// Drops the automatic categories first, so that changed rules reach every transaction.
    AllExceptManual,
}

/// How many transactions a re-run would look at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RerunCounts {
    pub uncategorized: usize,
    pub all_except_manual: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RerunOutcome {
    /// How many automatic categories were dropped first.
    pub cleared: usize,
    pub classification: ClassificationOutcome,
}
