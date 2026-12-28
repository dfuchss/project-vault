use vault_classification::SEED_CATEGORIES;
use vault_protocol::{AccountType, CategoryInput, CategoryKind, CategorySource, CommandError};
use vault_store::{NewCategory, NewRule, RuleSource};

use crate::support::{RESTAURANTS, TestEngine, booking, payment};

fn donations(keywords: &[&str]) -> CategoryInput {
    CategoryInput {
        name: " Spenden ".to_owned(),
        kind: CategoryKind::Expense,
        color: "#445566".to_owned(),
        keywords: keywords.iter().map(|&keyword| keyword.to_owned()).collect(),
    }
}

#[test]
fn an_older_vault_gets_the_current_categories_and_rules() {
    let test = TestEngine::new().reopen_after(|vault| {
        vault.delete_category("cat-salary").unwrap();
        vault.delete_category("cat-income").unwrap();
        vault
            .insert_category(&NewCategory {
                id: "cat-income",
                name: "Einkommen",
                kind: CategoryKind::Income,
                color: Some("#2E7D53"),
                is_system: true,
            })
            .unwrap();
        for (keyword, category_id, source) in [
            ("LOHN", "cat-income", RuleSource::Seed),
            ("MYSHOP", "cat-shopping", RuleSource::User),
        ] {
            let rule = NewRule {
                keyword,
                category_id,
                priority: 0,
                source,
            };
            vault.add_rule(&rule).unwrap();
        }
    });
    let vault = test.vault();
    let categories = vault.categories().unwrap();
    assert_eq!(categories.len(), SEED_CATEGORIES.len());
    let name = |id: &str| {
        let found = categories.iter().find(|category| category.id == id);
        found.unwrap().name.as_str()
    };
    assert_eq!(name("cat-income"), "Weitere Einkünfte");
    assert_eq!(name("cat-salary"), "Gehalt");

    let rules = vault.category_rules().unwrap();
    let of = |keyword: &str| -> Vec<&str> {
        let found = rules.iter().filter(|rule| rule.keyword == keyword);
        found.map(|rule| rule.category_id.as_str()).collect()
    };
    assert_eq!(of("LOHN"), ["cat-salary"]);
    assert_eq!(of("MYSHOP"), ["cat-shopping"]);
    let reopened = test.reopen_after(|_| ()).vault();
    assert_eq!(reopened.category_rules().unwrap(), rules);
}

#[test]
fn savings_are_transfers_and_their_interest_is_income() {
    let test = TestEngine::new();
    let account = test.add_account(AccountType::Tagesgeld);
    test.add(
        &account,
        &[
            payment("Max Mustermann"),
            booking(None, "Zinsen/Kontoabschluss", 1476),
            booking(None, "Steuer auf Zinsen", -300),
        ],
    );
    test.classify();
    for (text, category) in [
        ("Max", "cat-transfers"),
        ("Kontoabschluss", "cat-income"),
        ("Steuer", "cat-transfers"),
    ] {
        let row = test.find(text);
        assert_eq!(row.category_id.as_deref(), Some(category), "{text}");
        assert_eq!(row.category_source, Some(CategorySource::SeedRule));
    }
}

#[test]
fn known_merchants_are_categorized() {
    let test = TestEngine::new();
    test.giro_with(&[
        "REWE.Markt/Musterstadt",
        "AMZN.Mktp.DE.X",
        "Deutsche Kreditbank Berlin KREDITKARTENABRECHNUNG",
        "Random Person 123",
    ]);
    assert_eq!(test.classify().committed, 3);
    for (text, category) in [
        ("REWE", Some("cat-groceries")),
        ("AMZN", Some("cat-shopping")),
        ("KREDITKARTENABRECHNUNG", Some("cat-transfers")),
        ("Random", None),
    ] {
        assert_eq!(test.category_of(text).as_deref(), category, "{text}");
    }
}

#[test]
fn a_credit_never_gets_an_expense_category() {
    let test = TestEngine::new();
    let account = test.add_account(AccountType::Giro);
    let credit = |name, purpose| booking(Some(name), purpose, 24990);
    test.add(
        &account,
        &[
            credit("AMZN Mktp DE", "Rueckerstattung Bestellung"),
            credit("Techniker Krankenkasse", "Erstattung Zahnarzt"),
            credit("Arbeitgeber GmbH", "Nettobezuege 07/2026"),
            credit("Stadtwerke Musterstadt", "Nebenkostenabrechnung Guthaben"),
        ],
    );
    test.classify();
    let categories = test.engine.overview().unwrap();
    for row in test.vault().transactions(&account).unwrap() {
        for id in [&row.category_id, &row.suggested_category_id] {
            let kind = id
                .as_deref()
                .map(|id| categories.category(id).unwrap().kind);
            assert_ne!(kind, Some(CategoryKind::Expense), "{}", row.purpose);
        }
    }
    assert_eq!(
        test.category_of("Nettobezuege").as_deref(),
        Some("cat-salary")
    );
}

#[test]
fn a_disabled_category_loses_its_transactions_and_gets_no_new_ones() {
    let test = TestEngine::new();
    let account = test.giro_with(&["REWE.Markt.Eins/DE"]);
    // Older vaults hold credits in expense categories.
    test.add(&account, &[booking(Some("Laden"), "Erstattung", 500)]);
    test.classify();
    let refund = test.find("Erstattung").id;
    let manual = Some(CategorySource::Manual);
    test.vault()
        .set_transaction_category(&refund, Some("cat-groceries"), manual)
        .unwrap();

    test.engine
        .set_category_enabled("cat-groceries", false)
        .unwrap();
    assert_eq!(test.category_of("Eins").as_deref(), Some("cat-other"));
    assert_eq!(
        test.category_of("Erstattung").as_deref(),
        Some("cat-income")
    );
    test.add(&account, &[payment("REWE.Markt.Zwei/DE")]);
    test.classify();
    assert_eq!(test.category_of("Zwei"), None);

    test.engine
        .set_category_enabled("cat-groceries", true)
        .unwrap();
    test.classify();
    assert_eq!(test.category_of("Zwei").as_deref(), Some("cat-groceries"));
}

#[test]
fn the_keywords_of_an_own_category_can_be_replaced() {
    let test = TestEngine::new();
    let id = test
        .engine
        .add_category(&donations(&["BETTERPLACE"]))
        .unwrap();
    let account = test.giro_with(&["BETTERPLACE gemeinnuetzig"]);
    test.classify();
    assert_eq!(test.category_of("BETTERPLACE").as_ref(), Some(&id));

    test.engine
        .update_category(&id, &donations(&["GOFUNDME"]))
        .unwrap();
    test.add(
        &account,
        &[payment("Betterplace gGmbH"), payment("GOFUNDME")],
    );
    test.classify();
    assert_eq!(test.category_of("Betterplace"), None);
    assert_eq!(test.category_of("GOFUNDME").as_ref(), Some(&id));

    let managed = test.engine.managed_categories().unwrap();
    let own = managed.iter().find(|entry| entry.is_own).unwrap();
    assert_eq!(own.category.name, "Spenden");
    assert_eq!(own.keywords, ["GOFUNDME"]);
    assert_eq!(own.transaction_count, 2);

    test.engine.delete_category(&id).unwrap();
    assert_eq!(test.category_of("GOFUNDME"), None);
}

#[test]
fn built_in_categories_are_protected() {
    let test = TestEngine::new();
    let engine = &test.engine;
    let refused = Err(CommandError::CategoryProtected);
    assert_eq!(engine.delete_category("cat-groceries"), refused);
    let update = engine.update_category("cat-groceries", &donations(&[]));
    assert_eq!(update, refused);
    for id in ["cat-other", "cat-salary", "cat-transfers"] {
        assert_eq!(engine.set_category_enabled(id, false), refused);
    }
}

#[test]
fn the_models_never_suggest_other() {
    let test = TestEngine::with_embedder(RESTAURANTS);
    test.giro_with(&["Hans Meier"]);
    test.classify();
    assert_ne!(test.suggestion_for("Hans").as_deref(), Some("cat-other"));
}
