//! Synthetic vectors throughout, so nothing here depends on the model.

use vault_classification::EmbeddingClassifier;
use vault_classification::embedding::{DEFAULT_MIN_MARGIN, Labeled, cosine};

fn labeled(category: &str, vector: [f32; 3]) -> Labeled {
    Labeled {
        category_id: category.to_owned(),
        vector: vector.to_vec(),
    }
}

fn groceries() -> Labeled {
    labeled("groceries", [1.0, 0.0, 0.0])
}

fn restaurants() -> Labeled {
    labeled("restaurants", [0.0, 1.0, 0.0])
}

fn salary() -> Labeled {
    labeled("salary", [0.0, 0.0, 1.0])
}

fn all_three(min_margin: f32) -> EmbeddingClassifier {
    EmbeddingClassifier::new(vec![groceries(), restaurants(), salary()], min_margin)
}

#[test]
fn a_clear_winner_wins() {
    let classifier = EmbeddingClassifier::new(vec![groceries(), restaurants()], 0.1);
    let suggestion = classifier.classify(&[0.95, 0.1, 0.0], |_| true).unwrap();
    assert_eq!(suggestion.category_id, "groceries");
    assert!(suggestion.margin >= 0.1);
    assert!(suggestion.similarity > 0.9);
}

#[test]
fn an_ambiguous_query_yields_nothing_although_both_cosines_are_high() {
    let classifier = EmbeddingClassifier::new(vec![groceries(), restaurants()], 0.02);
    assert_eq!(classifier.classify(&[0.5, 0.5, 0.0], |_| true), None);
}

#[test]
fn the_margin_is_measured_between_categories_not_vectors() {
    let classifier = EmbeddingClassifier::new(
        vec![
            labeled("groceries", [1.0, 0.02, 0.0]),
            labeled("groceries", [1.0, 0.01, 0.0]),
            labeled("groceries", [0.99, 0.0, 0.0]),
            restaurants(),
        ],
        0.5,
    );
    let explanation = classifier.explain(&[1.0, 0.0, 0.0], |_| true);
    assert_eq!(explanation.decision.unwrap().category_id, "groceries");
    assert_eq!(explanation.scores.len(), 2);
    assert_eq!(explanation.runner_up.as_deref(), Some("restaurants"));
    assert!(explanation.margin.unwrap() > 0.9);
}

#[test]
fn a_lone_admissible_category_leads_against_zero() {
    let suggestion = all_three(0.5)
        .classify(&[0.3, 0.0, 0.9], |id| id == "salary")
        .unwrap();
    assert_eq!(suggestion.category_id, "salary");
    assert_eq!(suggestion.margin.to_bits(), suggestion.similarity.to_bits());

    let single = EmbeddingClassifier::new(vec![groceries()], 0.5);
    assert!(single.classify(&[1.0, 0.1, 0.0], |_| true).is_some());
}

#[test]
fn nothing_to_choose_from_yields_nothing() {
    assert_eq!(all_three(0.0).classify(&[1.0, 0.0, 0.0], |_| false), None);
    assert_eq!(all_three(0.0).classify(&[], |_| true), None);
    let empty = EmbeddingClassifier::new(vec![], 0.0);
    assert_eq!(empty.classify(&[1.0, 0.0, 0.0], |_| true), None);
}

#[test]
fn the_similarity_floor_rejects_a_degenerate_query() {
    let labeled = || vec![groceries(), restaurants()];
    let query = [0.2, 0.01, 5.0];
    let classifier = EmbeddingClassifier::new(labeled(), 0.01);
    assert_eq!(classifier.classify(&query, |_| true), None);
    let without_floor = EmbeddingClassifier::new(labeled(), 0.01).with_min_similarity(0.0);
    assert!(without_floor.classify(&query, |_| true).is_some());
}

#[test]
fn cosine_of_identical_and_orthogonal_vectors() {
    assert!((cosine(&[1.0, 2.0], &[1.0, 2.0]) - 1.0).abs() < 1e-6);
    assert!(cosine(&[1.0, 0.0], &[0.0, 1.0]).abs() < 1e-6);
}

#[test]
fn every_category_is_scored_and_ranked() {
    let explanation = all_three(DEFAULT_MIN_MARGIN).explain(&[0.9, 0.4, 0.1], |_| true);
    let ranked: Vec<&str> = explanation
        .scores
        .iter()
        .map(|s| s.category_id.as_str())
        .collect();
    assert_eq!(ranked, ["groceries", "restaurants", "salary"]);
    assert_eq!(explanation.winner.as_deref(), Some("groceries"));
    assert_eq!(explanation.runner_up.as_deref(), Some("restaurants"));
    let lead = explanation.scores[0].similarity - explanation.scores[1].similarity;
    assert_eq!(explanation.margin, Some(lead));
}

#[test]
fn ruled_out_categories_are_scored_but_take_no_part_in_the_decision() {
    let explanation = all_three(0.1).explain(&[0.9, 0.0, 0.5], |id| id == "salary");
    assert_eq!(explanation.scores[0].category_id, "groceries");
    assert!(!explanation.scores[0].admissible);
    assert_eq!(explanation.winner.as_deref(), Some("salary"));
    assert_eq!(explanation.runner_up, None);

    let nothing_admitted = all_three(0.1).explain(&[1.0, 0.0, 0.0], |_| false);
    assert_eq!(nothing_admitted.winner, None);
    assert_eq!(nothing_admitted.margin, None);
    assert_eq!(nothing_admitted.scores.len(), 3);
}

#[test]
fn an_undecided_query_still_reports_its_leader() {
    let explanation = all_three(0.2).explain(&[0.5, 0.5, 0.0], |_| true);
    assert!(explanation.winner.is_some());
    assert!(explanation.margin.unwrap() < 0.001);
    assert_eq!(explanation.decision, None);
}

#[test]
fn the_explained_decision_is_what_classify_returns() {
    let filters: [fn(&str) -> bool; 4] = [
        |_| true,
        |id| id == "salary",
        |id| id != "salary",
        |_| false,
    ];
    for min_margin in [0.0, 0.03, 0.3, 0.95] {
        let classifier = all_three(min_margin);
        for query in [
            [1.0, 0.0, 0.0],
            [0.5, 0.5, 0.0],
            [0.9, 0.4, 0.1],
            [0.0; 3],
            [-1.0, 0.2, 0.3],
        ] {
            for accepts in filters {
                let explained = classifier.explain(&query, accepts).decision;
                assert_eq!(classifier.classify(&query, accepts), explained);
            }
        }
    }
}
