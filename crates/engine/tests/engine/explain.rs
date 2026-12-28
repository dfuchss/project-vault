use vault_protocol::{
    AccountType, CategoryKind, CategorySource, ClassifierSettings, DecisionOutcome, ExplainRequest,
    ExplanationView, MergeVerdict, ModelState, RuleInput, RuleVerdict,
};

use crate::support::{RESTAURANTS, TestEngine, booking};

fn explain(test: &TestEngine, text: &str, amount_cents: i64) -> ExplanationView {
    let text = text.to_owned();
    test.engine
        .explain(&ExplainRequest::Sample { text, amount_cents })
        .unwrap()
}

fn verdict(explanation: &ExplanationView, keyword: &str) -> Option<RuleVerdict> {
    let mut rules = explanation.rules.iter();
    Some(rules.find(|rule| rule.keyword == keyword)?.verdict)
}

fn committed(category_id: &str, source: CategorySource) -> DecisionOutcome {
    DecisionOutcome::Committed {
        category_id: category_id.to_owned(),
        source,
    }
}

#[test]
fn the_sign_explains_why_the_first_rule_loses() {
    let test = TestEngine::with_embedder(RESTAURANTS);
    let text = "AMAZON.de Rueckerstattung Bestellung";
    let credit = explain(&test, text, 2499);
    assert_eq!(
        credit.allowed_kinds,
        [CategoryKind::Income, CategoryKind::Transfer]
    );
    assert_eq!(verdict(&credit, "AMAZON"), Some(RuleVerdict::WrongSign));
    assert_eq!(
        verdict(&credit, "RUECKERSTATTUNG"),
        Some(RuleVerdict::Winner)
    );
    assert_eq!(
        credit.outcome,
        committed("cat-transfers", CategorySource::SeedRule)
    );
    let debit = explain(&test, text, -2499);
    assert_eq!(verdict(&debit, "AMAZON"), Some(RuleVerdict::Winner));
    assert_eq!(
        debit.outcome,
        committed("cat-shopping", CategorySource::SeedRule)
    );
}

#[test]
fn a_beaten_rule_is_listed() {
    let test = TestEngine::new();
    test.engine
        .add_rule(&RuleInput {
            keyword: "MKTP".to_owned(),
            category_id: "cat-groceries".to_owned(),
            priority: 100,
        })
        .unwrap();
    let explanation = explain(&test, "AMZN Mktp DE Amazon", -1000);
    assert_eq!(verdict(&explanation, "MKTP"), Some(RuleVerdict::Winner));
    assert_eq!(verdict(&explanation, "AMZN"), Some(RuleVerdict::OutRanked));
    assert_eq!(
        verdict(&explanation, "AMAZON"),
        Some(RuleVerdict::OutRanked)
    );
    assert_eq!(
        explanation.outcome,
        committed("cat-groceries", CategorySource::UserRule)
    );
}

#[test]
fn a_rule_of_a_disabled_category_is_listed() {
    let test = TestEngine::new();
    test.engine
        .set_category_enabled("cat-shopping", false)
        .unwrap();
    let explanation = explain(&test, "AMAZON EU S.A R.L.", -1999);
    let amazon = verdict(&explanation, "AMAZON");
    assert_eq!(amazon, Some(RuleVerdict::CategoryDisabled));
    assert!(!matches!(
        explanation.outcome,
        DecisionOutcome::Committed { .. }
    ));
}

#[test]
fn the_word_model_shows_what_it_decided_on() {
    let test = TestEngine::with_embedder(RESTAURANTS);
    let explanation = explain(&test, "Trattoria Napoli", -2300);
    assert_eq!(explanation.statistical.state, ModelState::Ran);
    let words = explanation.statistical.details.unwrap();
    assert!(words.unknown_words.contains(&"TRATTORIA".to_owned()));
    if let Some(decision) = words.decision {
        let best = words.scores.iter().find(|score| score.is_admissible);
        assert_eq!(decision, best.unwrap().category_id);
        assert!(words.confidence >= explanation.statistical.threshold);
    }
    let meaning = explanation.embedding.details.unwrap();
    assert_eq!(meaning.decision.as_deref(), Some("cat-restaurants"));
    assert_eq!(meaning.winner.unwrap().category_id, "cat-restaurants");
    assert!(meaning.margin.unwrap() > 0.9);
}

#[test]
fn a_model_that_did_not_run_says_why() {
    let test = TestEngine::new();
    let offline = explain(&test, "REWE SAGT DANKE", -1234);
    assert_eq!(offline.statistical.state, ModelState::Ran);
    assert_eq!(offline.embedding.state, ModelState::Missing);
    assert_eq!(offline.embedding.details, None);
    test.engine
        .save_classifier_settings(ClassifierSettings {
            statistical_enabled: false,
            embedding_enabled: false,
            ..ClassifierSettings::default()
        })
        .unwrap();
    let off = explain(&test, "REWE SAGT DANKE", -1234);
    assert_eq!(off.statistical.state, ModelState::SwitchedOff);
    assert_eq!(off.embedding.state, ModelState::SwitchedOff);
    assert_eq!(off.statistical.details, None);
    assert_eq!(off.merge.verdict, MergeVerdict::Nothing);
}

#[test]
fn the_explained_outcome_is_what_the_classifier_does() {
    let test = TestEngine::with_embedder(RESTAURANTS);
    let account = test.add_account(AccountType::Giro);
    let row = |name, purpose, amount| booking(Some(name), purpose, amount);
    test.add(
        &account,
        &[
            row("REWE SAGT DANKE", "Kartenzahlung", -2345),
            row("AMAZON.de", "Rueckerstattung Bestellung", 2499),
            row("Trattoria Napoli", "Kartenzahlung", -4200),
            row("Hans Meier", "Ueberweisung", -5000),
            row("Musterfirma GmbH", "Lohn/Gehalt Juli", 245_000),
        ],
    );
    let savings = test.add_account(AccountType::Tagesgeld);
    test.add(&savings, &[row("REWE", "Sparen", -100)]);
    test.classify();
    for row in test.engine.transactions(None).unwrap() {
        let request = ExplainRequest::Transaction(row.id.clone());
        let explained = test.engine.explain(&request).unwrap().outcome;
        let details = test.engine.transaction_details(&row.id).unwrap();
        let expected = match (row.category_id, row.suggested_category_id) {
            (Some(category_id), _) if row.account_id == savings => {
                DecisionOutcome::AccountDefault { category_id }
            }
            (Some(category_id), _) => committed(&category_id, details.category_source.unwrap()),
            (None, Some(category_id)) => DecisionOutcome::Suggested { category_id },
            (None, None) => DecisionOutcome::Nothing,
        };
        assert_eq!(explained, expected, "{:?}", row.counterparty);
    }
}
