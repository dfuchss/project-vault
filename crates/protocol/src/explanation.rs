//! Why a text gets its category: every step in the order the classifier takes it.

use serde::{Deserialize, Serialize};

use crate::{AccountType, CategoryKind, CategorySource, RuleSource};

/// What to explain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExplainRequest {
    /// A stored transaction, by its id.
    Transaction(String),
    /// Any text with the amount that decides which categories fit.
    Sample { text: String, amount_cents: i64 },
}

/// The decision as it would be made now, which may differ from the one made back then.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExplanationView {
    pub text: String,
    pub amount_cents: i64,
    /// The kinds of categories that the sign of the amount allows.
    pub allowed_kinds: Vec<CategoryKind>,
    /// Set if the type of the account decides. The steps below did not apply then.
    pub account_default: Option<AccountDefault>,
    /// Every rule whose keyword occurs in the text, best first.
    pub rules: Vec<MatchingRule>,
    pub statistical: StatisticalStep,
    pub embedding: EmbeddingStep,
    pub merge: MergeStep,
    pub outcome: DecisionOutcome,
    /// How many categories and transactions the models learned from.
    pub category_count: usize,
    pub example_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountDefault {
    pub account_type: AccountType,
    pub category_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchingRule {
    pub keyword: String,
    pub category_id: String,
    pub priority: i32,
    pub source: RuleSource,
    /// Where the keyword was found, in characters.
    pub position: usize,
    pub verdict: RuleVerdict,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RuleVerdict {
    Winner,
    /// It could have applied, but a better rule did.
    OutRanked,
    /// Its category does not fit the sign of the amount.
    WrongSign,
    CategoryDisabled,
}

/// Whether a model took part, or why not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModelState {
    Ran,
    SwitchedOff,
    /// This build has no such model, or it cannot be loaded.
    Missing,
    /// There are no categories to learn.
    Untrained,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StatisticalStep {
    pub state: ModelState,
    /// The confidence a suggestion needs.
    pub threshold: f64,
    /// `None` unless the model ran.
    pub details: Option<StatisticalDetails>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StatisticalDetails {
    /// The category it suggests, if it is confident enough.
    pub decision: Option<String>,
    /// The confidence in the best category, whether it is enough or not.
    pub confidence: f64,
    /// Best first.
    pub scores: Vec<StatisticalScore>,
    /// What the known words contributed, the most decisive first.
    pub words: Vec<WordEvidence>,
    pub unknown_words: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StatisticalScore {
    pub category_id: String,
    pub log_score: f64,
    /// Between 0 and 1. Only for display, the decision does not use it.
    pub share: f64,
    /// Whether the sign of the amount allows the category.
    pub is_admissible: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WordEvidence {
    pub word: String,
    /// Its weight in the text.
    pub weight: f64,
    pub toward_winner: f64,
    /// How much it favoured the winner over the runner-up.
    pub lift: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EmbeddingStep {
    pub state: ModelState,
    /// The lead a suggestion needs.
    pub min_margin: f64,
    /// `None` unless the model ran.
    pub details: Option<EmbeddingDetails>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EmbeddingDetails {
    /// The category it suggests, if its lead is big enough.
    pub decision: Option<String>,
    pub winner: Option<SimilarCategory>,
    pub runner_up: Option<SimilarCategory>,
    /// The lead of the winner.
    pub margin: Option<f32>,
    /// Best first.
    pub scores: Vec<SimilarCategory>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SimilarCategory {
    pub category_id: String,
    pub similarity: f32,
    /// Whether the sign of the amount allows the category.
    pub is_admissible: bool,
}

/// The two suggestions become one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MergeStep {
    pub statistical: Option<Proposal>,
    pub embedding: Option<Proposal>,
    pub verdict: MergeVerdict,
    pub category_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Proposal {
    pub category_id: String,
    /// How far the model is above its own bar, between 0 and 1; 0.5 is exactly at the bar.
    pub strength: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MergeVerdict {
    Nothing,
    OnlyStatistical,
    OnlyEmbedding,
    Agreed,
    StatisticalStronger,
    EmbeddingStronger,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DecisionOutcome {
    /// The type of the account decides.
    AccountDefault { category_id: String },
    /// A rule decides.
    Committed {
        category_id: String,
        source: CategorySource,
    },
    /// The models propose it, and the user has to accept it.
    Suggested { category_id: String },
    /// The transaction stays without a category.
    Nothing,
}
