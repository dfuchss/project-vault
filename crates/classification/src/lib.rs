//! Categorises transactions on the device: keyword rules, a statistical model and embeddings.
//!
//! The rules decide (tier 1); the two models only suggest (tier 2). Every tier takes an `accepts`
//! predicate that filters the candidate categories before they are ranked, which is how the sign of
//! the amount rules categories out.

mod bundled_embedder;
mod embedder;
pub mod embedding;
pub mod rules;
mod seed;
pub mod statistical;
mod text;

pub use bundled_embedder::BundledEmbedder;
pub use embedder::{Embedder, EmbedderError, NoopEmbedder};
pub use embedding::EmbeddingClassifier;
pub use rules::{CategoryRule, RuleEngine, RuleSource, keyword_for};
pub use seed::{SEED_CATEGORIES, SeedCategory, seed_rules};
pub use statistical::StatisticalClassifier;
pub use text::fold;
