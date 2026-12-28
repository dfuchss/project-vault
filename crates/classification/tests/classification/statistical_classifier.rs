use vault_classification::StatisticalClassifier;

use crate::support::example;

fn classifier(min_confidence: f64) -> StatisticalClassifier {
    StatisticalClassifier::new(
        &[
            example("REWE Markt Musterstadt", "cat-groceries"),
            example("EDEKA Suedstadt Lebensmittel", "cat-groceries"),
            example("ALDI SUED Filiale", "cat-groceries"),
            example("Pizzeria Napoli Restaurant", "cat-restaurants"),
            example("Ristorante La Piazza Abendessen", "cat-restaurants"),
            example("Doener Imbiss Snack", "cat-restaurants"),
            example("Spotify Abo Streaming", "cat-subscriptions"),
            example("Netflix Monatsbeitrag", "cat-subscriptions"),
        ],
        min_confidence,
    )
}

fn category(min_confidence: f64, text: &str) -> Option<String> {
    classifier(min_confidence)
        .classify(text, |_| true)
        .map(|suggestion| suggestion.category_id)
}

#[test]
fn suggests_the_category_of_the_most_similar_examples() {
    assert_eq!(
        category(0.4, "LIDL Markt Lebensmittel").as_deref(),
        Some("cat-groceries")
    );
    assert_eq!(
        category(0.4, "Trattoria Roma Abendessen").as_deref(),
        Some("cat-restaurants")
    );
    assert_eq!(
        category(0.4, "Netflix Streaming").as_deref(),
        Some("cat-subscriptions")
    );
    // Trained as "Doener".
    assert_eq!(
        category(0.4, "Döner Palast").as_deref(),
        Some("cat-restaurants")
    );
}

#[test]
fn unknown_words_and_weak_evidence_yield_nothing() {
    assert_eq!(category(0.4, "Zzxqv Wxyz Qwerty"), None);
    assert_eq!(category(0.99, "Markt"), None);
}

#[test]
fn an_untrained_classifier_never_suggests() {
    assert_eq!(
        StatisticalClassifier::new(&[], 0.0).classify("REWE Markt", |_| true),
        None
    );
}

#[test]
fn the_confidence_is_a_probability() {
    let suggestion = classifier(0.0)
        .classify("REWE Lebensmittel", |_| true)
        .unwrap();
    assert!((0.0..=1.0).contains(&suggestion.confidence));
}

#[test]
fn a_filter_that_admits_nothing_yields_no_decision_but_all_scores() {
    let explanation = classifier(0.4).explain("REWE Markt", |_| false);
    assert_eq!(explanation.decision, None);
    assert_eq!(explanation.tokens, []);
    assert_eq!(explanation.scores.len(), 3);
    assert!(
        explanation
            .scores
            .iter()
            .all(|score| !score.admissible && score.share == 0.0)
    );
}
