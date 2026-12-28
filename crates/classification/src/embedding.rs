//! Tier 2, semantic: compares a transaction's vector with labeled ones, namely category prototypes
//! (zero-shot) and transactions that already have a category (few-shot).
//!
//! The decision is made on the margin, the lead of the best category over the next *other* one, not
//! on the cosine itself. The bundled model packs all German bank text into a narrow cone, where every
//! text scores 0.76 to 0.87 against every category, so a threshold on the cosine decides nothing.

use indexmap::IndexMap;

/// The knee of the margin sweep in the comparison harness: texts the model has no opinion about drop
/// out, the others are still covered.
pub const DEFAULT_MIN_MARGIN: f32 = 0.03;

/// Below anything the model yields for real text. It only keeps a degenerate vector from being
/// decided by the margin between two numbers near zero.
pub const DEFAULT_MIN_SIMILARITY: f32 = 0.35;

#[derive(Debug, Clone, PartialEq)]
pub struct Labeled {
    pub category_id: String,
    pub vector: Vec<f32>,
}

/// A proposed category, its cosine and its lead over the strongest other admissible category.
#[derive(Debug, Clone, PartialEq)]
pub struct Suggestion {
    pub category_id: String,
    pub similarity: f32,
    pub margin: f32,
}

/// One category's cosine to the query.
#[derive(Debug, Clone, PartialEq)]
pub struct CategoryScore {
    pub category_id: String,
    pub similarity: f32,
    pub admissible: bool,
}

/// Why the classifier decided as it did.
#[derive(Debug, Clone, PartialEq)]
pub struct Explanation {
    /// Every category by falling cosine. The inadmissible ones are marked rather than hidden, but
    /// take no part in the decision.
    pub scores: Vec<CategoryScore>,
    pub winner: Option<String>,
    pub runner_up: Option<String>,
    /// The winner's cosine.
    pub similarity: Option<f32>,
    pub margin: Option<f32>,
    pub min_margin: f32,
    pub min_similarity: f32,
    pub decision: Option<Suggestion>,
}

pub struct EmbeddingClassifier {
    labeled: Vec<Labeled>,
    min_margin: f32,
    min_similarity: f32,
}

/// A category and its best cosine.
type Scored<'a> = (&'a str, f32);

/// The best cosine per category, in the order of the labeled vectors, and the top two.
struct Ranking<'a> {
    per_category: IndexMap<&'a str, f32>,
    winner: Option<Scored<'a>>,
    runner_up: Option<Scored<'a>>,
}

impl EmbeddingClassifier {
    pub fn new(labeled: Vec<Labeled>, min_margin: f32) -> Self {
        Self {
            labeled,
            min_margin,
            min_similarity: DEFAULT_MIN_SIMILARITY,
        }
    }

    #[must_use]
    pub fn with_min_similarity(mut self, min_similarity: f32) -> Self {
        self.min_similarity = min_similarity;
        self
    }

    /// Proposes a category, or nothing when no admissible category wins clearly enough. Winner and
    /// runner-up are drawn from the accepted categories only.
    pub fn classify(&self, query: &[f32], accepts: impl Fn(&str) -> bool) -> Option<Suggestion> {
        self.decide(&self.rank(query, accepts))
    }

    /// The same computation as [`classify`](Self::classify), with its working shown.
    pub fn explain(&self, query: &[f32], accepts: impl Fn(&str) -> bool) -> Explanation {
        let ranking = self.rank(query, accepts);
        let mut scores: Vec<CategoryScore> = self
            .rank(query, |_| true)
            .per_category
            .into_iter()
            .map(|(category_id, similarity)| CategoryScore {
                category_id: category_id.to_owned(),
                similarity,
                admissible: ranking.per_category.contains_key(category_id),
            })
            .collect();
        scores.sort_by(|a, b| b.similarity.total_cmp(&a.similarity));
        Explanation {
            scores,
            winner: ranking.winner.map(|(id, _)| id.to_owned()),
            runner_up: ranking.runner_up.map(|(id, _)| id.to_owned()),
            similarity: ranking.winner.map(|(_, similarity)| similarity),
            margin: ranking.margin(),
            min_margin: self.min_margin,
            min_similarity: self.min_similarity,
            decision: self.decide(&ranking),
        }
    }

    fn rank(&self, query: &[f32], accepts: impl Fn(&str) -> bool) -> Ranking<'_> {
        // The best per category first: two examples of the same category must not look like a tie.
        let mut per_category: IndexMap<&str, f32> = IndexMap::new();
        for Labeled {
            category_id,
            vector,
        } in &self.labeled
        {
            if accepts(category_id) {
                let similarity = cosine(query, vector);
                let best = per_category.entry(category_id).or_insert(similarity);
                *best = best.max(similarity);
            }
        }
        let mut winner: Option<Scored> = None;
        let mut runner_up: Option<Scored> = None;
        for (category_id, similarity) in &per_category {
            // On a tie the category that was labeled first stays in front.
            let beats = |other: Option<Scored>| other.is_none_or(|(_, best)| *similarity > best);
            if beats(winner) {
                runner_up = winner.replace((category_id, *similarity));
            } else if beats(runner_up) {
                runner_up = Some((category_id, *similarity));
            }
        }
        Ranking {
            per_category,
            winner,
            runner_up,
        }
    }

    fn decide(&self, ranking: &Ranking) -> Option<Suggestion> {
        let (category_id, similarity) = ranking.winner?;
        let margin = ranking.margin()?;
        (similarity >= self.min_similarity && margin >= self.min_margin).then(|| Suggestion {
            category_id: category_id.to_owned(),
            similarity,
            margin,
        })
    }
}

impl Ranking<'_> {
    /// The winner's lead. Without a second category it is measured against zero, so that a lone
    /// category counts as confident.
    fn margin(&self) -> Option<f32> {
        let (_, best) = self.winner?;
        Some(best - self.runner_up.map_or(0.0, |(_, second)| second))
    }
}

/// The cosine of two vectors, or 0 when their lengths differ or one of them is zero.
pub fn cosine(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() {
        return 0.0;
    }
    let (mut dot, mut norm_a, mut norm_b) = (0.0_f32, 0.0_f32, 0.0_f32);
    for (x, y) in a.iter().zip(b) {
        dot += x * y;
        norm_a += x * x;
        norm_b += y * y;
    }
    let denominator = norm_a.sqrt() * norm_b.sqrt();
    if denominator == 0.0 {
        0.0
    } else {
        dot / denominator
    }
}
