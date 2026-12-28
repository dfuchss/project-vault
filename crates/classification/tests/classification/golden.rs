//! Every decision in the reference data of app version 0.5, reproduced without the embedding model.

use vault_classification::embedding::{Explanation, Labeled};
use vault_classification::rules::Candidate;
use vault_classification::statistical::DEFAULT_MIN_CONFIDENCE;
use vault_classification::{
    EmbeddingClassifier, RuleEngine, SEED_CATEGORIES, StatisticalClassifier, fold, keyword_for,
    seed_rules,
};

use crate::support::{
    EmbeddingResult, GOLDEN, GoldenRule, StatisticalCase, accepts, example, training_documents,
};

/// `ln` and `exp` may differ between math libraries in the last bit.
const TOLERANCE: f64 = 1e-12;

fn assert_close(actual: f64, expected: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= TOLERANCE,
        "{what}: {actual} instead of {expected}"
    );
}

#[test]
fn texts_fold_identically() {
    for case in &GOLDEN.normalizer {
        assert_eq!(fold(&case.input), case.output, "{:?}", case.input);
    }
}

#[test]
fn learned_keywords_are_identical() {
    for case in &GOLDEN.keyword_for {
        assert_eq!(keyword_for(&case.input), case.output, "{:?}", case.input);
    }
}

#[test]
fn the_seed_catalog_is_identical() {
    let categories: Vec<_> = GOLDEN
        .seed_categories
        .iter()
        .map(|c| {
            (
                c.id.as_str(),
                c.name.as_str(),
                c.kind.as_str(),
                c.color.as_str(),
            )
        })
        .collect();
    let ported: Vec<_> = SEED_CATEGORIES
        .iter()
        .map(|c| (c.id, c.name, c.kind.name(), c.color))
        .collect();
    assert_eq!(ported, categories);
    let rules: Vec<_> = GOLDEN.seed_rules.iter().map(GoldenRule::to_rule).collect();
    assert_eq!(seed_rules(), rules);
}

#[test]
fn rules_decide_and_explain_identically() {
    for set in &GOLDEN.rule_engine {
        let engine = RuleEngine::new(set.rules.iter().map(GoldenRule::to_rule));
        for query in &set.queries {
            let context = format!("{}: {:?} {}", set.name, query.text, query.amount_cents);
            let accepts = accepts(query.amount_cents);
            let best = engine.best_rule(&query.text, accepts).cloned();
            assert_eq!(
                best,
                query.best.as_ref().map(GoldenRule::to_rule),
                "{context}"
            );

            let folded = fold(&query.text);
            let candidates: Vec<_> = engine
                .explain(&query.text, accepts)
                .into_iter()
                .map(
                    |Candidate {
                         rule,
                         position,
                         accepted,
                     }| {
                        let index: usize = folded.chars().take(position).map(char::len_utf16).sum();
                        (rule.clone(), index, accepted)
                    },
                )
                .collect();
            let expected: Vec<_> = query
                .candidates
                .iter()
                .map(|c| (c.rule.to_rule(), c.index, c.accepted))
                .collect();
            assert_eq!(candidates, expected, "{context}");
        }
    }
}

fn statistical_model(case: &StatisticalCase) -> StatisticalClassifier {
    match case.model.as_str() {
        "samples" => {
            StatisticalClassifier::new(&training_documents(case.excluded), DEFAULT_MIN_CONFIDENCE)
        }
        "ties" => StatisticalClassifier::new(
            &[
                example("Alpha gemeinsam", "cat-leisure"),
                example("Beta gemeinsam", "cat-events"),
                example("Gamma gemeinsam", "cat-travel"),
            ],
            0.5,
        ),
        _ => StatisticalClassifier::new(&[], DEFAULT_MIN_CONFIDENCE),
    }
}

#[test]
fn the_statistical_model_decides_and_explains_identically() {
    for case in &GOLDEN.statistical {
        let context = format!("{} {:?} {}", case.model, case.text, case.amount_cents);
        let accepts = accepts(case.amount_cents);
        let model = statistical_model(case);
        let explanation = model.explain(&case.text, accepts);
        let decision = model.classify(&case.text, accepts);
        assert_eq!(decision, explanation.decision, "{context}");
        assert_eq!(
            decision.as_ref().map(|d| &d.category_id),
            case.decision.as_ref().map(|d| &d.category_id),
            "{context}"
        );
        if let (Some(decision), Some(expected)) = (decision, &case.decision) {
            assert_close(decision.confidence, expected.confidence, &context);
        }
        assert_eq!(explanation.unknown_tokens, case.unknown_tokens, "{context}");

        assert_eq!(explanation.tokens.len(), case.tokens.len(), "{context}");
        for (token, expected) in explanation.tokens.iter().zip(&case.tokens) {
            assert_eq!(token.token, expected.token, "{context}");
            assert_close(token.weight, expected.weight, &context);
            assert_close(token.toward_winner, expected.toward_winner, &context);
            assert_close(token.lift, expected.lift, &context);
        }
        assert_eq!(explanation.scores.len(), case.scores.len(), "{context}");
        for (score, expected) in explanation.scores.iter().zip(&case.scores) {
            assert_eq!(score.category_id, expected.category_id, "{context}");
            assert_eq!(score.admissible, expected.admissible, "{context}");
            assert_close(score.log_score, expected.log_score, &context);
            assert_close(score.share, expected.share, &context);
        }
    }
}

/// The reference orders exactly equal cosines by a hash of the category id, here the category
/// labeled first leads. So with a margin of zero the names may differ, but only among the tied categories.
fn assert_same_leaders(actual: &Explanation, expected: &EmbeddingResult, context: &str) {
    if expected.margin != Some(0.0) {
        assert_eq!(actual.winner, expected.winner, "{context}");
        assert_eq!(actual.runner_up, expected.runner_up, "{context}");
        return;
    }
    for leader in [&actual.winner, &actual.runner_up] {
        let is_tied = expected.scores.iter().any(|score| {
            Some(&score.category_id) == leader.as_ref()
                && Some(score.similarity) == expected.similarity
                && score.admissible
        });
        assert!(
            is_tied,
            "{leader:?} is not among the tied categories: {context}"
        );
    }
}

fn assert_same_explanation(actual: &Explanation, expected: &EmbeddingResult, context: &str) {
    assert_eq!(actual.similarity, expected.similarity, "{context}");
    assert_eq!(actual.margin, expected.margin, "{context}");
    assert_same_leaders(actual, expected, context);
    assert!(
        actual
            .scores
            .is_sorted_by(|a, b| a.similarity >= b.similarity),
        "{context}"
    );
    assert_eq!(actual.scores.len(), expected.scores.len(), "{context}");
    for expected in &expected.scores {
        let score = actual
            .scores
            .iter()
            .find(|s| s.category_id == expected.category_id)
            .unwrap();
        assert_eq!(score.similarity, expected.similarity, "{context}");
        assert_eq!(score.admissible, expected.admissible, "{context}");
    }
}

#[test]
fn the_embedding_classifier_decides_and_explains_identically() {
    for case in &GOLDEN.synthetic_embedding {
        let expected = &case.result;
        let context = format!(
            "{:?} {} {}",
            case.query, case.min_margin, expected.amount_cents
        );
        let labeled = case
            .labeled
            .iter()
            .map(|l| Labeled {
                category_id: l.category_id.clone(),
                vector: l.vector.clone(),
            })
            .collect();
        let classifier = EmbeddingClassifier::new(labeled, case.min_margin);
        let accepts = accepts(expected.amount_cents);
        let decision = classifier
            .classify(&case.query, accepts)
            .map(|d| d.category_id);
        assert_eq!(decision, expected.decision, "{context}");
        assert_same_explanation(
            &classifier.explain(&case.query, accepts),
            expected,
            &context,
        );
    }
}
