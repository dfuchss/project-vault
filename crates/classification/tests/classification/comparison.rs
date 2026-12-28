//! Prints precision and coverage of the classifiers on invented rows, so that thresholds are chosen
//! from data. Run it with
//! `cargo test -p vault-classification --features bundled-model -- --ignored --nocapture`.
//!
//! Every row uses merchants that are not seed keywords. Some rows have no right answer: without
//! them no threshold could ever be seen to help. Each row is classified by models that were trained
//! on all the others.

use vault_classification::embedding::{self, DEFAULT_MIN_MARGIN, DEFAULT_MIN_SIMILARITY, Labeled};
use vault_classification::statistical::{self, DEFAULT_MIN_CONFIDENCE};
use vault_classification::{
    BundledEmbedder, Embedder, EmbeddingClassifier, RuleEngine, StatisticalClassifier, seed_rules,
};

use crate::support::{GOLDEN, accepts, prototype_texts, training_documents};

type Predictions = Vec<Option<String>>;

fn predict(classify: impl Fn(usize) -> Option<String>) -> Predictions {
    (0..GOLDEN.samples.len()).map(classify).collect()
}

fn rule_category(index: usize) -> Option<String> {
    let sample = &GOLDEN.samples[index];
    RuleEngine::new(seed_rules())
        .best_rule(&sample.text, accepts(sample.amount_cents))
        .map(|rule| rule.category_id.clone())
}

fn statistical(index: usize, min_confidence: f64) -> Option<statistical::Suggestion> {
    let sample = &GOLDEN.samples[index];
    StatisticalClassifier::new(&training_documents(Some(index)), min_confidence)
        .classify(&sample.text, accepts(sample.amount_cents))
}

fn statistical_category(index: usize) -> Option<String> {
    statistical(index, DEFAULT_MIN_CONFIDENCE).map(|suggestion| suggestion.category_id)
}

/// The vectors of all prototypes and samples.
struct EmbeddingSpace {
    prototypes: Vec<Labeled>,
    samples: Vec<Vec<f32>>,
}

impl EmbeddingSpace {
    fn new(embedder: &impl Embedder) -> Self {
        let texts: Vec<&str> = GOLDEN
            .samples
            .iter()
            .map(|sample| sample.text.as_str())
            .collect();
        let prototypes = prototype_texts()
            .into_iter()
            .map(|(id, text)| Labeled {
                category_id: id.to_owned(),
                vector: embedder.embed(&[&text]).unwrap().remove(0),
            })
            .collect();
        Self {
            prototypes,
            samples: embedder.embed(&texts).unwrap(),
        }
    }

    fn classify(
        &self,
        index: usize,
        min_margin: f32,
        min_similarity: f32,
    ) -> Option<embedding::Suggestion> {
        let examples = GOLDEN
            .samples
            .iter()
            .zip(&self.samples)
            .enumerate()
            .filter_map(|(other, (sample, vector))| {
                let category_id = sample.gold.clone().filter(|_| other != index)?;
                Some(Labeled {
                    category_id,
                    vector: vector.clone(),
                })
            });
        let labeled = self.prototypes.iter().cloned().chain(examples).collect();
        EmbeddingClassifier::new(labeled, min_margin)
            .with_min_similarity(min_similarity)
            .classify(
                &self.samples[index],
                accepts(GOLDEN.samples[index].amount_cents),
            )
    }

    fn predict(&self, min_margin: f32, min_similarity: f32) -> Predictions {
        predict(|index| {
            Some(
                self.classify(index, min_margin, min_similarity)?
                    .category_id,
            )
        })
    }

    /// The app's policy: agreement wins, else the suggestion further above its own threshold.
    /// Without `normalized` the two scores are compared as they are, although their scales differ.
    fn merged(&self, index: usize, normalized: bool) -> Option<String> {
        let statistical = statistical(index, DEFAULT_MIN_CONFIDENCE);
        let embedding = self.classify(index, DEFAULT_MIN_MARGIN, DEFAULT_MIN_SIMILARITY);
        let (Some(statistical), Some(embedding)) = (&statistical, &embedding) else {
            return statistical
                .map(|s| s.category_id)
                .or(embedding.map(|e| e.category_id));
        };
        let prefers_statistical = if normalized {
            statistical.confidence - DEFAULT_MIN_CONFIDENCE
                >= f64::from(embedding.margin - DEFAULT_MIN_MARGIN)
        } else {
            statistical.confidence >= f64::from(embedding.similarity)
        };
        let winner = if prefers_statistical {
            &statistical.category_id
        } else {
            &embedding.category_id
        };
        Some(winner.clone())
    }

    fn print_spread(&self, label: &str, value: impl Fn(&embedding::Suggestion) -> f32) {
        for (group, has_gold) in [("in taxonomy", true), ("no gold", false)] {
            let mut values: Vec<f32> = (0..self.samples.len())
                .filter(|index| GOLDEN.samples[*index].gold.is_some() == has_gold)
                .map(|index| {
                    self.classify(index, -1.0, -1.0)
                        .as_ref()
                        .map_or(0.0, &value)
                })
                .collect();
            values.sort_by(f32::total_cmp);
            let quartile =
                |quarter: usize| values[(values.len() * quarter / 4).min(values.len() - 1)];
            println!(
                "{label}, {group}: min={:.3} p25={:.3} median={:.3} p75={:.3} max={:.3}",
                quartile(0),
                quartile(1),
                quartile(2),
                quartile(3),
                quartile(4)
            );
        }
    }
}

struct Score {
    predicted: usize,
    correct: usize,
    false_fires: usize,
}

impl Score {
    fn of(predictions: &Predictions) -> Self {
        let rows = || GOLDEN.samples.iter().zip(predictions);
        Self {
            predicted: rows().filter(|(_, category)| category.is_some()).count(),
            correct: rows()
                .filter(|(s, category)| category.is_some() && s.gold == **category)
                .count(),
            false_fires: rows()
                .filter(|(s, category)| category.is_some() && s.gold.is_none())
                .count(),
        }
    }
}

fn report(label: &str, predictions: &Predictions) -> Score {
    let score = Score::of(predictions);
    println!(
        "{label:<18}: {} of {} predictions correct, {} rows, {} fired without a right answer",
        score.correct,
        score.predicted,
        predictions.len(),
        score.false_fires
    );
    score
}

fn report_embeddings(space: &EmbeddingSpace) {
    space.print_spread("cosine", |suggestion| suggestion.similarity);
    space.print_spread("margin", |suggestion| suggestion.margin);
    for min_similarity in [0.62, 0.70, 0.75, 0.80, 0.85] {
        report(
            &format!("cosine {min_similarity:.2}"),
            &space.predict(0.0, min_similarity),
        );
    }
    for min_margin in [0.0, 0.01, 0.02, 0.03, 0.04, 0.05, 0.07, 0.10, 0.15] {
        let predictions = space.predict(min_margin, DEFAULT_MIN_SIMILARITY);
        report(&format!("margin {min_margin:.2}"), &predictions);
    }
    report("merged raw", &predict(|index| space.merged(index, false)));
    report(
        "merged normalized",
        &predict(|index| space.merged(index, true)),
    );

    let coverage =
        |min_margin| Score::of(&space.predict(min_margin, DEFAULT_MIN_SIMILARITY)).predicted;
    assert!(
        coverage(0.10) < coverage(0.0),
        "a higher margin must reduce the coverage"
    );
}

#[test]
#[ignore = "a report for tuning the thresholds, not a check"]
fn compare_the_classifiers() {
    let by_rules = predict(rule_category);
    report("rules only", &by_rules);
    for min_confidence in [0.55, 0.60, 0.65, 0.70, 0.80, 0.90] {
        let predictions = predict(|index| Some(statistical(index, min_confidence)?.category_id));
        report(&format!("statistical {min_confidence:.2}"), &predictions);
    }
    if BundledEmbedder.available() {
        report_embeddings(&EmbeddingSpace::new(&BundledEmbedder));
    } else {
        println!("embeddings: skipped, this build has no model");
    }

    let by_statistics = predict(statistical_category);
    let recovered = (0..by_rules.len())
        .filter(|index| by_rules[*index].is_none() && by_statistics[*index].is_some())
        .filter(|index| by_statistics[*index] == GOLDEN.samples[*index].gold)
        .count();
    println!("the statistical model recovers {recovered} rows the rules miss");
    assert!(recovered > 0);
    let score = Score::of(&by_statistics);
    assert!(
        score.correct * 2 >= score.predicted,
        "at least half of the predictions are right"
    );
}
