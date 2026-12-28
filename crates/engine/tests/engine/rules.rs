use vault_classification::embedding::DEFAULT_MIN_MARGIN;
use vault_protocol::{
    BuiltInRule, ClassifierSettings, CommandError, InputField, RuleInput, RuleSource, RuleView,
};

use crate::support::{TestEngine, WordEmbedder, payment};

fn rules(test: &TestEngine) -> Vec<RuleView> {
    test.engine.rules_view().unwrap().rules
}

fn rule(test: &TestEngine, keyword: &str) -> Option<RuleView> {
    let found: Vec<_> = rules(test)
        .into_iter()
        .filter(|rule| rule.keyword == keyword)
        .collect();
    assert!(found.len() <= 1, "several rules for {keyword}");
    found.into_iter().next()
}

fn input(keyword: &str, category_id: &str) -> RuleInput {
    RuleInput {
        keyword: keyword.to_owned(),
        category_id: category_id.to_owned(),
        priority: 100,
    }
}

fn removed(test: &TestEngine) -> Vec<BuiltInRule> {
    test.engine.rules_view().unwrap().removed_built_ins
}

#[test]
fn a_deleted_built_in_rule_stays_away_until_it_is_restored() {
    let test = TestEngine::new();
    let rewe = rule(&test, "REWE").unwrap();
    assert_eq!(rewe.source, RuleSource::Seed);
    test.engine.delete_rule(&rewe.id).unwrap();

    let test = test.reopen_after(|_| ());
    assert_eq!(rule(&test, "REWE"), None);
    let listed = removed(&test);
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].keyword, "REWE");

    test.engine.restore_rule(&listed[0]).unwrap();
    let restored = rule(&test, "REWE").unwrap();
    assert_eq!(restored.category_id, "cat-groceries");
    assert_eq!(removed(&test), []);
}

#[test]
fn an_edited_built_in_rule_belongs_to_the_user() {
    let test = TestEngine::new();
    let penny = rule(&test, "PENNY").unwrap();
    let change = input(" PENNYMARKT ", "cat-groceries");
    test.engine.update_rule(&penny.id, &change).unwrap();

    let test = test.reopen_after(|_| ());
    assert_eq!(rule(&test, "PENNY"), None);
    let edited = rule(&test, "PENNYMARKT").unwrap();
    assert_eq!((edited.source, edited.priority), (RuleSource::User, 100));
    test.giro_with(&["PENNYMARKT Filiale 12"]);
    test.classify();
    assert_eq!(
        test.category_of("PENNYMARKT").as_deref(),
        Some("cat-groceries")
    );
}

#[test]
fn the_record_of_a_rule_that_is_no_longer_built_in_is_dropped() {
    let test = TestEngine::new().reopen_after(|vault| {
        vault
            .suppress_rule("NOT-BUILT-IN", "cat-groceries")
            .unwrap();
    });
    assert!(test.vault().suppressed_rules().unwrap().is_empty());
}

#[test]
fn matches_are_counted_per_rule_whether_or_not_it_wins() {
    let test = TestEngine::new();
    let own = input("Dönerbude", "cat-restaurants");
    test.engine.add_rule(&own).unwrap();
    test.giro_with(&["Doenerbude Berlin REWE", "REWE SAGT DANKE"]);
    let count = |keyword| rule(&test, keyword).unwrap().match_count;
    assert_eq!(count("Dönerbude"), Some(1));
    assert_eq!(count("REWE"), Some(2));
    assert_eq!(count("IKEA"), Some(0));

    let mut counted = test.engine.rules_view().unwrap();
    for rule in &mut counted.rules {
        rule.match_count = None;
    }
    assert_eq!(test.engine.rules_without_counts().unwrap(), counted);
}

#[test]
fn the_tester_names_the_winning_rule() {
    let test = TestEngine::new();
    let winner = test.engine.test_rule("REWE SAGT DANKE 12345").unwrap();
    let winner = winner.unwrap();
    assert_eq!(winner.keyword, "REWE");
    assert_eq!(winner.category_id, "cat-groceries");
    let none = test.engine.test_rule("Zahlung an Privatperson").unwrap();
    assert_eq!(none, None);
}

#[test]
fn a_rule_needs_a_keyword() {
    let test = TestEngine::new();
    let refused = test.engine.add_rule(&input(" x ", "cat-shopping"));
    let field = InputField::Keyword;
    assert_eq!(refused, Err(CommandError::InvalidInput { field }));
}

#[test]
fn the_settings_belong_to_the_vault() {
    let test = TestEngine::new();
    let default = ClassifierSettings::default();
    assert_eq!(test.engine.classifier_settings().unwrap(), default);
    assert!((default.embedding_margin - f64::from(DEFAULT_MIN_MARGIN)).abs() < 1e-6);
    assert!(
        (default.statistical_threshold - vault_classification::statistical::DEFAULT_MIN_CONFIDENCE)
            .abs()
            < 1e-9
    );
    let tuned = ClassifierSettings {
        statistical_enabled: false,
        statistical_threshold: 0.81,
        embedding_enabled: true,
        embedding_margin: 0.042,
    };
    test.engine.save_classifier_settings(tuned).unwrap();
    let test = test.reopen_after(|_| ());
    assert_eq!(test.engine.classifier_settings().unwrap(), tuned);
}

#[test]
fn an_unreadable_or_outdated_setting_has_no_effect() {
    let test = TestEngine::new().reopen_after(|vault| {
        for (key, value) in [
            ("classification.embedding.threshold", "0.62"),
            ("classification.statistical.threshold", "high"),
            ("classification.statistical.enabled", "yes"),
        ] {
            vault.set_setting(key, value).unwrap();
        }
    });
    let settings = test.engine.classifier_settings().unwrap();
    assert_eq!(settings, ClassifierSettings::default());
}

#[test]
fn without_the_models_only_the_rules_decide() {
    let test = TestEngine::new();
    test.engine
        .save_classifier_settings(ClassifierSettings {
            statistical_enabled: false,
            embedding_enabled: false,
            ..ClassifierSettings::default()
        })
        .unwrap();
    test.giro_with(&["REWE Markt", "Unbekannt GmbH"]);
    let outcome = test.classify();
    assert_eq!((outcome.committed, outcome.suggested), (1, 0));
}

#[test]
fn the_settings_decide_how_sure_a_model_must_be() {
    // Restaurants lead groceries by 0.05 for the query.
    let test = TestEngine::with_embedder(WordEmbedder(&[
        ("RESTAURANT", [1.0, 0.0, 0.0]),
        ("LEBENSMITTEL", [0.95, 0.3122, 0.0]),
        ("ZWEIDEUTIG", [1.0, 0.0, 0.0]),
    ]));
    let settings = |embedding_margin| ClassifierSettings {
        statistical_enabled: false,
        embedding_margin,
        ..ClassifierSettings::default()
    };
    let account = test.giro_with(&["Zweideutig GmbH"]);
    test.engine
        .save_classifier_settings(settings(0.03))
        .unwrap();
    assert_eq!(test.classify().suggested, 1);
    assert_eq!(
        test.suggestion_for("Zweideutig GmbH").as_deref(),
        Some("cat-restaurants")
    );
    test.engine
        .save_classifier_settings(settings(0.10))
        .unwrap();
    test.add(&account, &[payment("Zweideutig AG")]);
    assert_eq!(test.classify().suggested, 0);

    test.engine
        .save_classifier_settings(ClassifierSettings {
            embedding_enabled: false,
            statistical_threshold: 1.0,
            ..ClassifierSettings::default()
        })
        .unwrap();
    assert_eq!(test.classify().suggested, 0);
}
