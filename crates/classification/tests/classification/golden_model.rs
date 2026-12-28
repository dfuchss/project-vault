//! Compares the bundled model with fixed reference vectors and decisions.
//!
//! Decisions must be identical, vectors only close. The reference was computed with ONNX Runtime
//! 1.18, this crate runs 1.31, and rounding differences between the two are amplified by the
//! dynamically quantised model. Tokens and pooling are not the cause: another binding of 1.31
//! yielded the vectors of this crate.

use vault_classification::embedding::{DEFAULT_MIN_MARGIN, Labeled, cosine};
use vault_classification::{BundledEmbedder, Embedder, EmbeddingClassifier};

use crate::support::{GOLDEN, accepts, labeled_samples_except, prototype_texts};

/// The lowest cosine measured on an ARM Mac is 0.9937 (for the empty text), and 0.9970 for bank text.
const MIN_COSINE: f32 = 0.993;

fn labeled(category_id: &str, text: &str) -> Labeled {
    let vector = BundledEmbedder.embed(&[text]).unwrap().remove(0);
    Labeled {
        category_id: category_id.to_owned(),
        vector,
    }
}

#[test]
fn vectors_match() {
    let mut lowest = 1.0_f32;
    for case in &GOLDEN.vectors {
        let vector = BundledEmbedder.embed(&[&case.text]).unwrap().remove(0);
        let similarity = cosine(&vector, &case.vector);
        lowest = lowest.min(similarity);
        assert!(similarity >= MIN_COSINE, "{similarity} for {:?}", case.text);
    }
    println!("lowest cosine with the reference vectors: {lowest}");
}

#[test]
fn decisions_are_identical() {
    let prototypes: Vec<Labeled> = prototype_texts()
        .iter()
        .map(|(id, text)| labeled(id, text))
        .collect();
    let mut flipped = Vec::new();
    let mut largest_score_drift = 0.0_f32;
    let mut largest_margin_drift = 0.0_f32;
    for case in &GOLDEN.embedding {
        let expected = &case.result;
        let samples = labeled_samples_except(case.excluded);
        let examples = samples
            .iter()
            .map(|sample| labeled(&sample.category_id, &sample.text));
        let classifier = EmbeddingClassifier::new(
            prototypes.iter().cloned().chain(examples).collect(),
            DEFAULT_MIN_MARGIN,
        );
        let query = BundledEmbedder.embed(&[&case.text]).unwrap().remove(0);
        let actual = classifier.explain(&query, accepts(expected.amount_cents));

        for expected in &expected.scores {
            let score = actual
                .scores
                .iter()
                .find(|s| s.category_id == expected.category_id)
                .unwrap();
            let drift = (score.similarity - expected.similarity).abs();
            largest_score_drift = largest_score_drift.max(drift);
        }
        let margins = (actual.margin.unwrap(), expected.margin.unwrap());
        largest_margin_drift = largest_margin_drift.max((margins.0 - margins.1).abs());
        let decision = actual.decision.map(|decision| decision.category_id);
        if decision != expected.decision {
            flipped.push((&case.text, decision, &expected.decision, margins));
        }
    }
    println!("largest drift: cosine {largest_score_drift}, margin {largest_margin_drift}");
    assert!(flipped.is_empty(), "{flipped:#?}");
}

#[test]
fn similar_meanings_are_close() {
    let vectors = BundledEmbedder
        .embed(&[
            "Trattoria Napoli Pizzeria Ristorante",
            "Bella Italia Restaurant",
            "Aral Tankstelle Benzin Diesel",
        ])
        .unwrap();
    assert!(cosine(&vectors[0], &vectors[1]) > cosine(&vectors[0], &vectors[2]));
}
