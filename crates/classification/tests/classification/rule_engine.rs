use vault_classification::rules::{CategoryRule, RuleEngine, RuleSource};
use vault_classification::{SEED_CATEGORIES, keyword_for, seed_rules};
use vault_protocol::CategoryKind;

use crate::support::sign_allows;

fn rule(keyword: &str, category_id: &str, priority: i32, source: RuleSource) -> CategoryRule {
    CategoryRule {
        keyword: keyword.to_owned(),
        category_id: category_id.to_owned(),
        priority,
        source,
    }
}

fn categorize(text: &str) -> Option<String> {
    category_of(&RuleEngine::new(seed_rules()), text)
}

fn category_of(engine: &RuleEngine, text: &str) -> Option<String> {
    engine
        .best_rule(text, |_| true)
        .map(|rule| rule.category_id.clone())
}

fn categorize_amount(text: &str, amount_cents: i64) -> Option<String> {
    RuleEngine::new(seed_rules())
        .best_rule(text, |id| sign_allows(amount_cents, id))
        .map(|rule| rule.category_id.clone())
}

#[track_caller]
fn assert_categories(cases: &[(&str, &str)]) {
    for (text, category) in cases {
        assert_eq!(categorize(text).as_deref(), Some(*category), "{text}");
    }
}

#[test]
fn seed_rules_categorize_common_merchants() {
    assert_categories(&[
        ("REWE.Markt/Musterstadt/../DE", "cat-groceries"),
        ("AMZN.Mktp.DE.JN0PS5SL5/AMZN.COM.BIL", "cat-shopping"),
        ("Spotify/Stockholm/../SE", "cat-subscriptions"),
        ("TOTAL Tankstelle Berlin", "cat-fuel"),
        ("FitnessStudio McFit Muenchen", "cat-leisure"),
        ("Booking.com Amsterdam", "cat-travel"),
        ("FLIXBUS DE Fernbus", "cat-mobility"),
        ("Pizzeria Napoli", "cat-restaurants"),
        ("Shop Apotheke Versand", "cat-drugstore"),
        ("Stadtwerke Stromrechnung", "cat-utilities"),
        ("APPLE.COM/BILL ITUNES", "cat-subscriptions"),
        ("Eventim Konzert Tickets", "cat-events"),
        ("CinemaxX Kino", "cat-events"),
    ]);
    assert_eq!(categorize("Some unknown counterparty"), None);
}

#[test]
fn savings_settlements_and_refunds_are_transfers() {
    assert_categories(&[
        ("Dauerauftrag Sparen", "cat-transfers"),
        ("Umbuchung Tagesgeld", "cat-transfers"),
        ("Kreditkartenabrechnung Mastercard", "cat-transfers"),
        ("Erstattung Krankenkasse", "cat-transfers"),
        ("Rueckzahlung Finanzamt", "cat-transfers"),
        ("Eigenuebertrag auf Tagesgeld", "cat-transfers"),
    ]);
}

#[test]
fn salary_is_apart_from_other_income() {
    assert_categories(&[
        ("Gehalt Muster GmbH", "cat-salary"),
        ("Muster AG Lohn/Gehalt", "cat-salary"),
        ("Rente Deutsche Rentenversicherung", "cat-income"),
        ("Kindergeld Familienkasse", "cat-income"),
    ]);
}

#[test]
fn user_rules_outrank_seed_rules() {
    let user_rule = rule("AMZN", "cat-groceries", 100, RuleSource::User);
    let engine = RuleEngine::new(seed_rules().into_iter().chain([user_rule]));
    assert_eq!(
        category_of(&engine, "AMZN.Mktp.DE").as_deref(),
        Some("cat-groceries")
    );
}

#[test]
fn unrelated_words_do_not_match() {
    assert_eq!(categorize("Betrag wurde gezahlt am 01.07."), None);
    assert_eq!(categorize("Leon Mustermann"), None);
    assert_eq!(categorize("Tierheim Musterstadt e.V."), None);
}

#[test]
fn umlaut_spelling_does_not_affect_matching() {
    assert_categories(&[
        ("Döner Imbiss Musterstadt", "cat-restaurants"),
        ("BAFOEG Amt fuer Ausbildungsfoerderung", "cat-income"),
        ("BAföG Amt für Ausbildungsförderung", "cat-income"),
    ]);
    let engine = RuleEngine::new([rule("MÜLLER", "cat-drugstore", 100, RuleSource::User)]);
    assert_eq!(
        category_of(&engine, "MUELLER Drogeriemarkt").as_deref(),
        Some("cat-drugstore")
    );
}

#[test]
fn learned_keywords_identify_the_merchant() {
    for (counterparty, keyword) in [
        ("REWE.Markt/Musterstadt/../DE", "REWE"),
        ("AMZN.Mktp.DE.JN0PS5SL5", "AMZN"),
        ("1+1 Telecom GmbH", "TELECOM"),
        ("Döner Palast", "DOENER"),
        ("Müller Handels GmbH", "MUELLER"),
        // A short first word is usually a bank or product prefix, unless there is nothing longer.
        ("DKB Visa Debit", "VISA"),
        ("KFC", "KFC"),
    ] {
        assert_eq!(keyword_for(counterparty), keyword);
    }
}

#[test]
fn incoming_money_never_gets_an_expense_category() {
    for text in [
        "AMZN Mktp DE Rueckerstattung Bestellung",
        "Zalando SE Rueckzahlung Retoure",
        "Techniker Krankenkasse Erstattung Zahnarzt",
        "Telekom GmbH Gutschrift Storno Rechnung",
        "Eventim Ticket Rueckerstattung Konzert abgesagt",
    ] {
        let category = categorize_amount(text, 4990).unwrap();
        let kind = SEED_CATEGORIES
            .iter()
            .find(|seed| seed.id == category)
            .unwrap()
            .kind;
        assert_ne!(kind, CategoryKind::Expense, "{text}");
    }
}

#[test]
fn a_rejected_front_runner_falls_through() {
    let refund = categorize_amount("AMZN Mktp DE Rueckerstattung Bestellung", 4990);
    assert_eq!(refund.as_deref(), Some("cat-transfers"));
    let purchase = categorize_amount("AMZN Mktp DE Bestellung", -4990);
    assert_eq!(purchase.as_deref(), Some("cat-shopping"));
}

#[test]
fn income_keywords_do_not_apply_to_money_going_out() {
    let salary = categorize_amount("Muster GmbH Gehaltszahlung", 250_000);
    assert_eq!(salary.as_deref(), Some("cat-salary"));
    assert_eq!(categorize_amount("Verguetung Dienstleister", -25_000), None);
}

#[test]
fn keywords_match_whole_words() {
    for (text, amount_cents, category) in [
        (
            "Arbeitgeber GmbH Nettobezuege 05/2026",
            250_000,
            "cat-salary",
        ),
        ("Muster AG Nettolohn Juni", 250_000, "cat-salary"),
        ("NETTO Marken-Discount Musterstadt", -2350, "cat-groceries"),
        ("Mieteinnahme Wohnung Musterstr 5", 65_000, "cat-income"),
        ("Miete Wohnung Musterstr 5", -65_000, "cat-housing"),
    ] {
        assert_eq!(
            categorize_amount(text, amount_cents).as_deref(),
            Some(category),
            "{text}"
        );
    }
    let engine = RuleEngine::new([rule("NETTO", "cat-groceries", 0, RuleSource::Seed)]);
    assert_eq!(category_of(&engine, "Nettolohn Juni"), None);
}

#[test]
fn a_plural_or_store_number_does_not_break_a_match() {
    assert_categories(&[
        ("Restaurante Da Vinci", "cat-restaurants"),
        ("Restaurantes El Puerto", "cat-restaurants"),
        ("MCDONALDS450 Musterstadt", "cat-restaurants"),
        ("Hotels.com Buchung", "cat-travel"),
    ]);
}

fn explained_engine() -> RuleEngine {
    RuleEngine::new([
        rule("AMAZON", "cat-shopping", 0, RuleSource::Seed),
        rule("RUECKERSTATTUNG", "cat-transfers", 0, RuleSource::Seed),
        rule("PRIME", "cat-subscriptions", 0, RuleSource::Seed),
        rule("AMAZON PRIME", "cat-subscriptions", 0, RuleSource::Seed),
        rule("AMZN", "cat-groceries", 100, RuleSource::User),
    ])
}

#[test]
fn every_matching_rule_is_listed_in_rank_order() {
    let engine = explained_engine();
    let candidates = engine.explain("AMAZON PRIME AMZN Mktp DE", |_| true);
    let keywords: Vec<&str> = candidates.iter().map(|c| c.rule.keyword.as_str()).collect();
    assert_eq!(keywords, ["AMZN", "AMAZON PRIME", "AMAZON", "PRIME"]);
    assert!(candidates.iter().all(|candidate| candidate.accepted));
    assert_eq!(engine.explain("STADTWERKE MUSTERSTADT", |_| true), []);
}

#[test]
fn the_position_counts_characters_of_the_folded_text() {
    let engine = explained_engine();
    let candidates = engine.explain("€ an AMAZON EU", |_| true);
    assert_eq!(candidates[0].position, 5);
}

#[test]
fn rejected_candidates_stay_in_the_list() {
    let engine = explained_engine();
    let candidates = engine.explain("AMAZON.de Rueckerstattung", |id| id == "cat-transfers");
    let verdicts: Vec<_> = candidates
        .iter()
        .map(|c| (c.rule.keyword.as_str(), c.accepted))
        .collect();
    assert_eq!(verdicts, [("AMAZON", false), ("RUECKERSTATTUNG", true)]);
}

#[test]
fn the_first_accepted_candidate_is_the_best_rule() {
    let engine = explained_engine();
    let filters: [fn(&str) -> bool; 4] = [
        |_| true,
        |id| id == "cat-transfers",
        |id| id != "cat-shopping",
        |_| false,
    ];
    for text in [
        "AMAZON PRIME AMZN Mktp DE",
        "AMAZON.de Rueckerstattung",
        "PRIME VIDEO",
        "STADTWERKE MUSTERSTADT",
        "amzn mktp de*ab1c2",
    ] {
        for accepts in filters {
            let explained = engine
                .explain(text, accepts)
                .into_iter()
                .find(|c| c.accepted);
            assert_eq!(
                engine.best_rule(text, accepts),
                explained.map(|c| c.rule),
                "{text}"
            );
        }
    }
}
