//! The two models that suggest categories, and how their suggestions become one.

use vault_classification::{
    EmbedderError, EmbeddingClassifier, StatisticalClassifier, embedding::Labeled,
    statistical::Example,
};
use vault_protocol::{ClassifierSettings, MergeStep, MergeVerdict, Proposal};
use vault_store::Transaction;

use crate::{
    catalog::{Catalog, text_of},
    vectors::Vectors,
};

/// What the models learn from: the name and the keywords of each category, and the transactions
/// that have one.
pub(crate) struct TrainingData {
    /// Per category its name, then its keywords.
    categories: Vec<(String, Vec<String>)>,
    examples: Vec<Example>,
}

impl TrainingData {
    pub(crate) fn new<'a>(
        catalog: &Catalog,
        transactions: impl IntoIterator<Item = &'a Transaction>,
    ) -> Self {
        let categories = catalog
            .categories
            .iter()
            .filter(|category| catalog.is_suggestable(&category.id))
            .map(|category| {
                let keywords = catalog
                    .rules
                    .iter()
                    .filter(|rule| rule.category_id == category.id)
                    .map(|rule| rule.keyword.clone());
                let words = std::iter::once(category.name.clone())
                    .chain(keywords)
                    .collect();
                (category.id.clone(), words)
            })
            .collect();
        let examples = transactions
            .into_iter()
            .filter_map(|transaction| {
                let category_id = transaction.category_id.as_ref()?;
                catalog.is_suggestable(category_id).then(|| Example {
                    text: text_of(transaction),
                    category_id: category_id.clone(),
                })
            })
            .collect();
        Self {
            categories,
            examples,
        }
    }

    pub(crate) fn category_count(&self) -> usize {
        self.categories.len()
    }

    pub(crate) fn example_count(&self) -> usize {
        self.examples.len()
    }

    /// The labeled texts for the embeddings: one prototype per category, then the examples.
    pub(crate) fn embedded_texts(&self) -> Vec<Example> {
        let prototypes = self.categories.iter().map(|(id, words)| Example {
            text: words.join(" "),
            category_id: id.clone(),
        });
        prototypes.chain(self.examples.iter().cloned()).collect()
    }

    pub(crate) fn statistical(&self, min_confidence: f64) -> StatisticalClassifier {
        let mut documents: Vec<Example> = self
            .categories
            .iter()
            .flat_map(|(id, words)| {
                words.iter().map(|word| Example {
                    text: word.clone(),
                    category_id: id.clone(),
                })
            })
            .collect();
        documents.extend_from_slice(&self.examples);
        StatisticalClassifier::new(&documents, min_confidence)
    }

    /// Slow unless `vectors` knows the [`embedded_texts`](Self::embedded_texts).
    pub(crate) fn embedding(
        &self,
        vectors: &Vectors,
        min_margin: f32,
    ) -> Result<EmbeddingClassifier, EmbedderError> {
        let labeled: Result<Vec<Labeled>, EmbedderError> = self
            .embedded_texts()
            .into_iter()
            .map(|example| {
                Ok(Labeled {
                    vector: vectors.of(&example.text)?,
                    category_id: example.category_id,
                })
            })
            .collect();
        Ok(EmbeddingClassifier::new(labeled?, min_margin))
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "scores are compared as 32-bit floats, the precision of the cosines"
)]
pub(crate) const fn single(number: f64) -> f32 {
    number as f32
}

pub(crate) fn statistical_proposal(
    suggestion: vault_classification::statistical::Suggestion,
    settings: &ClassifierSettings,
) -> Proposal {
    Proposal {
        category_id: suggestion.category_id,
        strength: relative_strength(
            single(suggestion.confidence),
            single(settings.statistical_threshold),
        ),
    }
}

pub(crate) fn embedding_proposal(
    suggestion: vault_classification::embedding::Suggestion,
    settings: &ClassifierSettings,
) -> Proposal {
    Proposal {
        category_id: suggestion.category_id,
        strength: relative_strength(suggestion.margin, single(settings.embedding_margin)),
    }
}

/// How far a score is above the bar it had to clear, as a fraction of that bar, squashed to 0..1.
///
/// The confidence of the statistical model and the margin of the embeddings have different scales.
/// Compared directly, or by their distance to the bar, the model with the wider range would always
/// win.
fn relative_strength(score: f32, threshold: f32) -> f32 {
    // A bar of zero accepts everything; this only keeps the ratio finite.
    let bar = threshold.max(1e-6);
    let excess = f64::from((score - bar) / bar);
    1.0 / (1.0 + single((-excess).exp()))
}

/// Makes one suggestion of two: agreement wins, else the one further above its own bar.
pub(crate) fn merge(statistical: Option<Proposal>, embedding: Option<Proposal>) -> MergeStep {
    let verdict = match (&statistical, &embedding) {
        (None, None) => MergeVerdict::Nothing,
        (Some(_), None) => MergeVerdict::OnlyStatistical,
        (None, Some(_)) => MergeVerdict::OnlyEmbedding,
        (Some(a), Some(b)) if a.category_id == b.category_id => MergeVerdict::Agreed,
        (Some(a), Some(b)) if a.strength >= b.strength => MergeVerdict::StatisticalStronger,
        (Some(_), Some(_)) => MergeVerdict::EmbeddingStronger,
    };
    let chosen = match verdict {
        MergeVerdict::OnlyEmbedding | MergeVerdict::EmbeddingStronger => &embedding,
        _ => &statistical,
    };
    MergeStep {
        category_id: chosen.as_ref().map(|proposal| proposal.category_id.clone()),
        verdict,
        statistical,
        embedding,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proposal(category_id: &str, score: f32, threshold: f32) -> Proposal {
        Proposal {
            category_id: category_id.to_owned(),
            strength: relative_strength(score, threshold),
        }
    }

    #[test]
    fn a_score_at_its_own_bar_is_half_strong_on_either_scale() {
        for bar in [0.65, 0.03] {
            assert!((relative_strength(bar, bar) - 0.5).abs() < 1e-6);
        }
        assert!(relative_strength(0.0, 0.0) <= 0.5);
        assert!(relative_strength(0.1, 0.0).is_finite());
    }

    #[test]
    fn a_decisive_margin_beats_a_barely_confident_word_model() {
        // Compared directly, 0.70 would beat 0.09.
        let merged = merge(
            Some(proposal("a", 0.70, 0.65)),
            Some(proposal("b", 0.09, 0.03)),
        );
        assert_eq!(merged.verdict, MergeVerdict::EmbeddingStronger);
        assert_eq!(merged.category_id.as_deref(), Some("b"));
        let merged = merge(
            Some(proposal("a", 0.99, 0.65)),
            Some(proposal("b", 0.031, 0.03)),
        );
        assert_eq!(merged.verdict, MergeVerdict::StatisticalStronger);
        assert_eq!(merged.category_id.as_deref(), Some("a"));
    }

    #[test]
    fn agreement_and_single_proposals_need_no_comparison() {
        let stat = || Some(proposal("a", 0.7, 0.65));
        let chosen = |merged: MergeStep| (merged.verdict, merged.category_id);
        let a = Some("a".to_owned());
        assert_eq!(
            chosen(merge(stat(), Some(proposal("a", 0.2, 0.03)))),
            (MergeVerdict::Agreed, a.clone())
        );
        assert_eq!(
            chosen(merge(stat(), None)),
            (MergeVerdict::OnlyStatistical, a.clone())
        );
        assert_eq!(
            chosen(merge(None, stat())),
            (MergeVerdict::OnlyEmbedding, a)
        );
        assert_eq!(chosen(merge(None, None)), (MergeVerdict::Nothing, None));
    }
}
