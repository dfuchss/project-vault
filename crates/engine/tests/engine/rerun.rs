use std::{
    cell::RefCell,
    sync::atomic::{AtomicBool, Ordering},
};

use vault_classification::{Embedder, EmbedderError};
use vault_protocol::{CategorySource, ClassifierSettings, ProgressStage, RerunScope, RuleInput};

use crate::support::{RESTAURANTS, TestEngine};

fn rule_id(test: &TestEngine, keyword: &str) -> String {
    let rules = test.engine.rules_view().unwrap().rules;
    let rule = rules.into_iter().find(|rule| rule.keyword == keyword);
    rule.unwrap().id
}

#[test]
fn a_re_run_of_the_uncategorized_leaves_the_categories_alone() {
    let test = TestEngine::new();
    test.giro_with(&["REWE Markt"]);
    test.classify();
    test.engine.delete_rule(&rule_id(&test, "REWE")).unwrap();
    test.classify();
    assert_eq!(test.category_of("REWE").as_deref(), Some("cat-groceries"));
}

#[test]
fn one_account_is_categorized_without_the_others() {
    let test = TestEngine::new();
    let account = test.giro_with(&["REWE Markt"]);
    let other = test.giro_with(&["ALDI SUED"]);
    let outcome = test.engine.classify_account(&account, &|_| ()).unwrap();
    assert_eq!(outcome.committed, 1);
    assert_eq!(test.category_of("REWE").as_deref(), Some("cat-groceries"));
    assert_eq!(test.category_of("ALDI"), None);
    test.engine.delete_account(&other).unwrap();
    assert!(test.engine.classify_account(&other, &|_| ()).is_err());
}

#[test]
fn a_re_run_of_everything_follows_the_rules_but_never_touches_a_manual_choice() {
    let test = TestEngine::new();
    test.giro_with(&["REWE Markt", "ALDI SUED", "LIDL Filiale"]);
    test.classify();
    let aldi = test.find("ALDI").id;
    test.engine.apply_to_one(&aldi, "cat-shopping").unwrap();
    let retargeted = RuleInput {
        keyword: "REWE".to_owned(),
        category_id: "cat-drugstore".to_owned(),
        priority: 100,
    };
    let rewe = rule_id(&test, "REWE");
    test.engine.update_rule(&rewe, &retargeted).unwrap();
    test.engine.delete_rule(&rule_id(&test, "LIDL")).unwrap();

    let outcome = test
        .engine
        .rerun_classification(RerunScope::AllExceptManual, &|_| ())
        .unwrap();
    assert_eq!(outcome.cleared, 2);
    assert_eq!(outcome.classification.committed, 1);
    assert_eq!(test.category_of("REWE").as_deref(), Some("cat-drugstore"));
    assert_eq!(test.category_of("LIDL"), None);
    let aldi = test.find("ALDI");
    assert_eq!(aldi.category_id.as_deref(), Some("cat-shopping"));
    assert_eq!(aldi.category_source, Some(CategorySource::Manual));
}

#[test]
fn the_counts_say_what_a_re_run_will_look_at() {
    let test = TestEngine::new();
    test.giro_with(&["REWE Markt", "Unbekannt GmbH"]);
    test.classify();
    let counts = || {
        let counts = test.engine.rerun_counts().unwrap();
        (counts.uncategorized, counts.all_except_manual)
    };
    assert_eq!(counts(), (1, 2));
    let id = test.find("Unbekannt").id;
    test.engine.apply_to_one(&id, "cat-other").unwrap();
    assert_eq!(counts(), (0, 1));
}

#[test]
fn a_run_reports_how_many_texts_are_embedded() {
    let test = TestEngine::with_embedder(RESTAURANTS);
    test.giro_with(&["Trattoria Napoli", "Hans Meier"]);
    let reports = RefCell::new(Vec::new());
    test.engine
        .rerun_classification(RerunScope::Uncategorized, &|progress| {
            assert_eq!(progress.stage, ProgressStage::Suggesting);
            reports.borrow_mut().push((progress.done, progress.total));
        })
        .unwrap();
    let reports = reports.into_inner();
    assert_eq!(reports.first().unwrap().0, 0);
    let last = reports.last().unwrap();
    assert!(last.0 == last.1 && last.1 > 2, "{reports:?}");
}

/// An embedder that loads but cannot embed.
struct BrokenEmbedder;

impl Embedder for BrokenEmbedder {
    fn available(&self) -> bool {
        true
    }

    fn embed(&self, _texts: &[&str]) -> Result<Vec<Vec<f32>>, EmbedderError> {
        Err(EmbedderError::Inference("out of memory".to_owned()))
    }
}

#[test]
fn a_failing_embedding_model_costs_only_its_own_suggestions() {
    let test = TestEngine::with_embedder(BrokenEmbedder);
    test.giro_with(&["Nordwand Eins", "Nordwand Zwei", "Nordwand Drei"]);
    for text in ["Eins", "Zwei"] {
        let id = test.find(text).id;
        test.engine.apply_to_one(&id, "cat-leisure").unwrap();
    }
    test.engine
        .save_classifier_settings(ClassifierSettings {
            statistical_threshold: 0.3,
            ..ClassifierSettings::default()
        })
        .unwrap();
    let outcome = test.classify();
    assert!(outcome.embedding_failed);
    assert_eq!(test.suggestion_for("Drei").as_deref(), Some("cat-leisure"));
}

/// An embedder during whose first run the user picks a category.
struct InterruptedEmbedder {
    change: Box<dyn Fn() + Send + Sync>,
    is_done: AtomicBool,
}

impl Embedder for InterruptedEmbedder {
    fn available(&self) -> bool {
        true
    }

    fn embed(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>, EmbedderError> {
        if !self.is_done.swap(true, Ordering::Relaxed) {
            (self.change)();
        }
        RESTAURANTS.embed(texts)
    }
}

#[test]
fn a_category_picked_during_a_run_wins_over_its_suggestion() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("v.pvault");
    let prepared = TestEngine::new();
    prepared.giro_with(&["Trattoria Napoli", "Trattoria Roma"]);
    std::fs::copy(prepared.engine.path(), &path).unwrap();
    let id = prepared.find("Napoli").id;
    let changed = path.clone();
    // The engine must not hold the vault while it embeds, or this would fail.
    let change = move || {
        let vault = vault_store::Vault::open(&changed).unwrap();
        let manual = Some(CategorySource::Manual);
        vault
            .set_transaction_category(&id, Some("cat-leisure"), manual)
            .unwrap();
    };
    let embedder = InterruptedEmbedder {
        change: Box::new(change),
        is_done: AtomicBool::new(false),
    };
    let engine = vault_engine::Engine::open(&path, std::sync::Arc::new(embedder)).unwrap();
    let outcome = engine
        .rerun_classification(RerunScope::Uncategorized, &|_| ())
        .unwrap();
    assert_eq!(outcome.classification.suggested, 1);
    let rows = engine.transactions(None).unwrap();
    let napoli = rows
        .iter()
        .find(|row| row.counterparty.as_deref() == Some("Trattoria Napoli"))
        .unwrap();
    assert_eq!(napoli.category_id.as_deref(), Some("cat-leisure"));
    assert_eq!(napoli.suggested_category_id, None);
}
