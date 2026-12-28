use vault_protocol::{AccountType, CategorySource, CommandError, CorrectionOutcome, Item};
use vault_store::RuleSource;

use crate::support::{RESTAURANTS, TestEngine, booking, payment};

const NO_KEYWORDS: [&str; 0] = [];

fn user_keywords(test: &TestEngine) -> Vec<String> {
    let rules = test.vault().category_rules().unwrap();
    rules
        .into_iter()
        .filter(|rule| rule.source == RuleSource::User)
        .map(|rule| rule.keyword)
        .collect()
}

#[test]
fn embeddings_only_suggest_and_accepting_commits() {
    let test = TestEngine::with_embedder(RESTAURANTS);
    test.giro_with(&["Trattoria Napoli"]);
    let outcome = test.classify();
    assert_eq!((outcome.committed, outcome.suggested), (0, 1));
    let row = test.find("Trattoria");
    assert_eq!(row.category_id, None);
    assert_eq!(
        row.suggested_category_id.as_deref(),
        Some("cat-restaurants")
    );
    let details = test.engine.transaction_details(&row.id).unwrap();
    assert_eq!(details.acceptable_suggestion, row.suggested_category_id);

    let accepted = test.engine.propose_category(&row.id, "cat-restaurants");
    assert_eq!(accepted.unwrap(), CorrectionOutcome::Applied);
    let row = test.find("Trattoria");
    assert_eq!(row.category_id.as_deref(), Some("cat-restaurants"));
    assert_eq!(row.category_source, Some(CategorySource::Manual));
    assert_eq!(row.suggested_category_id, None);
}

#[test]
fn a_dismissed_suggestion_leaves_no_category() {
    let test = TestEngine::with_embedder(RESTAURANTS);
    test.giro_with(&["Trattoria Napoli"]);
    test.classify();
    let row = test.find("Trattoria");
    test.engine.dismiss_suggestion(&row.id).unwrap();
    let row = test.find("Trattoria");
    assert_eq!((row.category_id, row.suggested_category_id), (None, None));
}

#[test]
fn a_correction_asks_first_if_others_look_alike() {
    let test = TestEngine::new();
    test.giro_with(&["REWE.Markt.Eins/DE", "REWE.Markt.Zwei/DE"]);
    let id = test.find("Eins").id;
    let outcome = test.engine.propose_category(&id, "cat-shopping").unwrap();
    assert_eq!(
        outcome,
        CorrectionOutcome::NeedsConfirmation {
            keyword: "REWE".to_owned(),
            other_matches: 1,
        }
    );
    assert_eq!(test.category_of("Eins"), None);

    test.engine.apply_to_one(&id, "cat-shopping").unwrap();
    assert_eq!(test.category_of("Eins").as_deref(), Some("cat-shopping"));
    assert_eq!(test.category_of("Zwei"), None);
    assert_eq!(user_keywords(&test), NO_KEYWORDS);
}

#[test]
fn learning_reaches_similar_transactions_that_already_have_a_category() {
    let test = TestEngine::new();
    test.giro_with(&["REWE.Markt.Eins/DE", "REWE.Markt.Zwei/DE"]);
    test.classify();
    assert_eq!(test.category_of("Zwei").as_deref(), Some("cat-groceries"));
    let id = test.find("Eins").id;
    test.engine
        .apply_and_learn(&id, "cat-restaurants", None)
        .unwrap();
    let other = test.find("Zwei");
    assert_eq!(other.category_id.as_deref(), Some("cat-restaurants"));
    assert_eq!(other.category_source, Some(CategorySource::UserRule));
}

#[test]
fn learning_never_changes_what_the_user_picked() {
    let test = TestEngine::new();
    test.giro_with(&["REWE.Markt.Eins/DE", "REWE.Markt.Zwei/DE"]);
    for (text, category) in [("Eins", "cat-shopping"), ("Zwei", "cat-restaurants")] {
        let id = test.find(text).id;
        test.engine.apply_and_learn(&id, category, None).unwrap();
    }
    assert_eq!(test.category_of("Eins").as_deref(), Some("cat-shopping"));
    assert_eq!(test.category_of("Zwei").as_deref(), Some("cat-restaurants"));
    assert_eq!(user_keywords(&test), ["REWE"]);
}

#[test]
fn a_purchase_does_not_teach_the_refunds() {
    let test = TestEngine::new();
    let account = test.add_account(AccountType::Giro);
    let shop = Some("Kaufhaus Musterstadt");
    test.add(
        &account,
        &[
            booking(shop, "Einkauf", -1160),
            booking(shop, "Retoure Gutschrift", 2499),
        ],
    );
    let id = test.find("Einkauf").id;
    test.engine
        .apply_and_learn(&id, "cat-shopping", None)
        .unwrap();
    assert_eq!(test.category_of("Retoure"), None);
    let others = test
        .engine
        .count_keyword_matches(&id, "cat-shopping", "KAUFHAUS");
    assert_eq!(others, Ok(0));
}

#[test]
fn without_a_counterparty_the_purpose_teaches() {
    let test = TestEngine::new();
    let account = test.add_account(AccountType::Giro);
    let fee = |month: &str| booking(None, &format!("Beitrag Kletterhalle {month}/2026"), -1160);
    test.add(&account, &[fee("07"), fee("08")]);
    let id = test.find("07/2026").id;
    test.engine
        .apply_and_learn(&id, "cat-leisure", None)
        .unwrap();
    assert_eq!(test.category_of("08/2026").as_deref(), Some("cat-leisure"));

    test.add(&account, &[fee("09")]);
    test.classify();
    assert_eq!(test.category_of("09/2026").as_deref(), Some("cat-leisure"));
}

#[test]
fn a_booking_number_is_never_learned() {
    let test = TestEngine::new();
    let account = test.add_account(AccountType::Giro);
    test.add(
        &account,
        &[booking(None, "8829301 Rechnung Hausverwaltung", -1160)],
    );
    let id = test.find("8829301").id;
    test.engine
        .apply_and_learn(&id, "cat-housing", None)
        .unwrap();
    assert_eq!(user_keywords(&test), ["RECHNUNG"]);
}

#[test]
fn learning_ignores_how_umlauts_are_written() {
    let test = TestEngine::new();
    test.giro_with(&["Doenerhaus Karlsruhe", "Dönerhaus Karlsruhe"]);
    let id = test.find("Doenerhaus").id;
    test.engine
        .apply_and_learn(&id, "cat-restaurants", None)
        .unwrap();
    assert_eq!(
        test.category_of("Dönerhaus").as_deref(),
        Some("cat-restaurants")
    );
}

#[test]
fn the_user_decides_how_far_a_keyword_reaches() {
    let test = TestEngine::new();
    test.giro_with(&[
        "Supermarkt Fil 12 Karlsruhe",
        "Supermarkt Fil 12 Ettlingen",
        "Supermarkt Fil 99 Berlin",
    ]);
    let id = test.find("Karlsruhe").id;
    let count = |keyword: &str| {
        test.engine
            .count_keyword_matches(&id, "cat-groceries", keyword)
            .unwrap()
    };
    assert_eq!(count("SUPERMARKT"), 2);
    assert_eq!(count("Supermarkt Fil 12"), 1);
    assert_eq!(count("BAECKEREI"), 0);
    assert_eq!(count(" "), 0);

    test.engine
        .apply_and_learn(&id, "cat-groceries", Some(" Supermarkt Fil 12 "))
        .unwrap();
    assert_eq!(
        test.category_of("Ettlingen").as_deref(),
        Some("cat-groceries")
    );
    assert_eq!(test.category_of("Berlin"), None);
    assert_eq!(user_keywords(&test), ["SUPERMARKT FIL 12"]);
}

#[test]
fn a_category_must_fit_the_transaction() {
    let test = TestEngine::new();
    test.giro_with(&["Musterladen"]);
    let id = test.find("Musterladen").id;
    let engine = &test.engine;
    engine.set_category_enabled("cat-leisure", false).unwrap();
    for (category, error) in [
        ("cat-salary", CommandError::CategoryNotAllowed),
        ("cat-leisure", CommandError::CategoryNotAllowed),
        (
            "cat-unknown",
            CommandError::Missing {
                item: Item::Category,
            },
        ),
    ] {
        assert_eq!(engine.apply_to_one(&id, category), Err(error));
    }
    let gone = engine.apply_to_one("gone", "cat-shopping");
    let item = Item::Transaction;
    assert_eq!(gone, Err(CommandError::Missing { item }));
}

#[test]
fn a_bulk_assignment_teaches_nothing_and_can_be_undone() {
    let test = TestEngine::with_embedder(RESTAURANTS);
    let account = test.giro_with(&["REWE Markt", "Trattoria Napoli", "Hans Meier"]);
    test.classify();
    test.add(&account, &[payment("REWE Filiale")]);
    let before = test.vault().transactions(&account).unwrap();
    let ids = ["REWE Markt", "Trattoria", "Hans"].map(|text| test.find(text).id);

    let done = test.engine.assign_category(&ids, "cat-leisure").unwrap();
    for text in ["REWE Markt", "Trattoria", "Hans"] {
        let row = test.find(text);
        assert_eq!(row.category_id.as_deref(), Some("cat-leisure"));
        assert_eq!(row.category_source, Some(CategorySource::Manual));
        assert_eq!(row.suggested_category_id, None);
    }
    assert_eq!(test.category_of("REWE Filiale"), None);
    assert_eq!(user_keywords(&test), NO_KEYWORDS);

    test.engine.undo_assignment(&done).unwrap();
    assert_eq!(test.vault().transactions(&account).unwrap(), before);
}

#[test]
fn a_bulk_assignment_is_all_or_nothing() {
    let test = TestEngine::new();
    let account = test.giro_with(&["Musterladen"]);
    test.add(&account, &[booking(Some("Erstattung"), "", 500)]);
    let ids = ["Musterladen", "Erstattung"].map(|text| test.find(text).id);
    let refused = test.engine.assign_category(&ids, "cat-shopping");
    assert_eq!(refused, Err(CommandError::CategoryNotAllowed));
    assert_eq!(test.category_of("Musterladen"), None);
    assert!(test.engine.assign_category(&ids, "cat-transfers").is_ok());
}
