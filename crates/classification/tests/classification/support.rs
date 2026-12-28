//! The golden file (reference data exported once from app version 0.5), and the model inputs built
//! from it.

use std::sync::LazyLock;

use serde::Deserialize;
use vault_classification::statistical::Example;
use vault_classification::{CategoryRule, RuleSource, SEED_CATEGORIES, seed_rules};
use vault_protocol::category_allowed_for_amount;

pub(crate) static GOLDEN: LazyLock<Golden> = LazyLock::new(|| {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/golden/classification.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
});

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Golden {
    pub normalizer: Vec<TextCase>,
    pub keyword_for: Vec<TextCase>,
    pub seed_categories: Vec<GoldenCategory>,
    pub seed_rules: Vec<GoldenRule>,
    pub rule_engine: Vec<RuleSet>,
    pub samples: Vec<Sample>,
    pub statistical: Vec<StatisticalCase>,
    pub synthetic_embedding: Vec<SyntheticCase>,
    #[cfg(feature = "bundled-model")]
    pub vectors: Vec<VectorCase>,
    #[cfg(feature = "bundled-model")]
    pub embedding: Vec<ModelCase>,
}

#[derive(Deserialize)]
pub(crate) struct TextCase {
    pub input: String,
    pub output: String,
}

#[derive(Deserialize)]
pub(crate) struct GoldenCategory {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub color: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GoldenRule {
    pub keyword: String,
    pub category_id: String,
    pub priority: i32,
    pub source: String,
}

impl GoldenRule {
    pub(crate) fn to_rule(&self) -> CategoryRule {
        CategoryRule {
            keyword: self.keyword.clone(),
            category_id: self.category_id.clone(),
            priority: self.priority,
            source: RuleSource::from_name(&self.source).unwrap(),
        }
    }
}

#[derive(Deserialize)]
pub(crate) struct RuleSet {
    pub name: String,
    pub rules: Vec<GoldenRule>,
    pub queries: Vec<RuleQuery>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RuleQuery {
    pub text: String,
    pub amount_cents: i64,
    pub best: Option<GoldenRule>,
    pub candidates: Vec<GoldenCandidate>,
}

#[derive(Deserialize)]
pub(crate) struct GoldenCandidate {
    pub rule: GoldenRule,
    /// In UTF-16 units.
    pub index: usize,
    pub accepted: bool,
}

/// An invented transaction. `gold` is empty when the only right answer is to propose nothing.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Sample {
    pub text: String,
    pub gold: Option<String>,
    pub amount_cents: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StatisticalCase {
    pub model: String,
    pub excluded: Option<usize>,
    pub text: String,
    pub amount_cents: i64,
    pub decision: Option<GoldenSuggestion>,
    pub tokens: Vec<GoldenToken>,
    pub scores: Vec<GoldenClassScore>,
    pub unknown_tokens: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GoldenSuggestion {
    pub category_id: String,
    pub confidence: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GoldenToken {
    pub token: String,
    pub weight: f64,
    pub toward_winner: f64,
    pub lift: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GoldenClassScore {
    pub category_id: String,
    pub log_score: f64,
    pub share: f64,
    pub admissible: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SyntheticCase {
    pub labeled: Vec<GoldenLabeled>,
    pub query: Vec<f32>,
    pub min_margin: f32,
    pub result: EmbeddingResult,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GoldenLabeled {
    pub category_id: String,
    pub vector: Vec<f32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EmbeddingResult {
    pub amount_cents: i64,
    pub decision: Option<String>,
    pub winner: Option<String>,
    pub runner_up: Option<String>,
    pub similarity: Option<f32>,
    pub margin: Option<f32>,
    pub scores: Vec<GoldenCategoryScore>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GoldenCategoryScore {
    pub category_id: String,
    pub similarity: f32,
    pub admissible: bool,
}

#[cfg(feature = "bundled-model")]
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct VectorCase {
    pub text: String,
    pub vector: Vec<f32>,
}

#[cfg(feature = "bundled-model")]
#[derive(Deserialize)]
pub(crate) struct ModelCase {
    pub excluded: Option<usize>,
    pub text: String,
    pub result: EmbeddingResult,
}

const OTHER_CATEGORY: &str = "cat-other";

/// The candidate filter the app applies: the sign of the amount, and "Sonstiges" is never proposed.
pub(crate) fn accepts(amount_cents: i64) -> impl Fn(&str) -> bool + Copy {
    move |id| id != OTHER_CATEGORY && sign_allows(amount_cents, id)
}

pub(crate) fn sign_allows(amount_cents: i64, category_id: &str) -> bool {
    SEED_CATEGORIES
        .iter()
        .find(|category| category.id == category_id)
        .is_none_or(|category| category_allowed_for_amount(amount_cents, category.kind))
}

pub(crate) fn example(text: &str, category_id: &str) -> Example {
    Example {
        text: text.to_owned(),
        category_id: category_id.to_owned(),
    }
}

/// The seed keywords and category names as training documents.
pub(crate) fn seed_documents() -> Vec<Example> {
    let keywords = seed_rules().into_iter().map(|rule| Example {
        text: rule.keyword,
        category_id: rule.category_id,
    });
    let names = SEED_CATEGORIES
        .iter()
        .map(|category| example(category.name, category.id));
    keywords
        .chain(names)
        .filter(|document| document.category_id != OTHER_CATEGORY)
        .collect()
}

/// Every sample with a right answer except the one at `excluded`.
pub(crate) fn labeled_samples_except(excluded: Option<usize>) -> Vec<Example> {
    GOLDEN
        .samples
        .iter()
        .enumerate()
        .filter(|(index, _)| Some(*index) != excluded)
        .filter_map(|(_, sample)| Some(example(&sample.text, sample.gold.as_deref()?)))
        .collect()
}

pub(crate) fn training_documents(excluded: Option<usize>) -> Vec<Example> {
    [seed_documents(), labeled_samples_except(excluded)].concat()
}

/// Category id and the text its zero-shot prototype vector is made from.
pub(crate) fn prototype_texts() -> Vec<(&'static str, String)> {
    let rules = seed_rules();
    SEED_CATEGORIES
        .iter()
        .filter(|category| category.id != OTHER_CATEGORY)
        .map(|category| {
            let keywords = rules
                .iter()
                .filter(|rule| rule.category_id == category.id)
                .map(|rule| rule.keyword.as_str());
            let words: Vec<&str> = std::iter::once(category.name).chain(keywords).collect();
            (category.id, words.join(" "))
        })
        .collect()
}
