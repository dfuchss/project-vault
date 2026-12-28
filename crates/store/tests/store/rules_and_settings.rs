use std::collections::{BTreeMap, HashSet};

use jiff::civil::date;
use vault_store::{Cadence, NewManualRecurring, NewRule, RuleSource, Vault};

use crate::support::TestVault;

fn rule<'a>(keyword: &'a str, category_id: &'a str, source: RuleSource) -> NewRule<'a> {
    let priority = if source == RuleSource::User { 100 } else { 0 };
    NewRule {
        keyword,
        category_id,
        priority,
        source,
    }
}

fn keywords(vault: &Vault) -> Vec<String> {
    let rules = vault.category_rules().unwrap();
    rules.into_iter().map(|rule| rule.keyword).collect()
}

#[test]
fn rules_come_by_priority_and_can_be_rewritten() {
    let test = TestVault::new();
    let vault = &test.vault;
    let penny = vault
        .add_rule(&rule("PENNY", "cat-a", RuleSource::Seed))
        .unwrap();
    vault
        .add_rule(&rule("ALDI", "cat-a", RuleSource::Seed))
        .unwrap();
    assert_eq!(keywords(vault), ["PENNY", "ALDI"]);
    vault
        .update_rule(&penny, &rule("PENNYMARKT", "cat-b", RuleSource::User))
        .unwrap();

    let rewritten = vault.category_rules().unwrap().remove(0);
    assert_eq!(rewritten.id, penny);
    assert_eq!(rewritten.keyword, "PENNYMARKT");
    assert_eq!(rewritten.category_id, "cat-b");
    assert_eq!(rewritten.priority, 100);
    assert_eq!(rewritten.source, RuleSource::User);
}

#[test]
fn rules_can_be_deleted_by_id_keyword_and_category() {
    let test = TestVault::new();
    let vault = &test.vault;
    let first = vault.add_rule(&rule("A", "x", RuleSource::Seed)).unwrap();
    vault.add_rule(&rule("B", "x", RuleSource::Seed)).unwrap();
    vault.add_rule(&rule("B", "y", RuleSource::User)).unwrap();
    vault.add_rule(&rule("C", "z", RuleSource::Seed)).unwrap();

    vault.delete_rule(&first).unwrap();
    assert_eq!(keywords(vault), ["B", "B", "C"]);
    vault.delete_user_rules_by_keyword("B").unwrap();
    vault.delete_user_rules_by_keyword("C").unwrap();
    assert_eq!(keywords(vault), ["B", "C"], "built-in rules stay");
    vault.delete_rules_by_category("x").unwrap();
    assert_eq!(keywords(vault), ["C"]);
}

#[test]
fn settings_and_suppressions_survive_reopening() {
    let test = TestVault::new();
    test.vault.set_setting("threshold", "0.42").unwrap();
    test.vault.set_setting("threshold", "0.51").unwrap();
    test.vault.suppress_rule("müller", "cat-groceries").unwrap();
    let test = test.reopen();
    let vault = &test.vault;
    assert_eq!(
        vault.settings().unwrap(),
        BTreeMap::from([("threshold".to_owned(), "0.51".to_owned())])
    );
    assert_eq!(
        vault.suppressed_rules().unwrap(),
        HashSet::from([("MÜLLER".to_owned(), "cat-groceries".to_owned())])
    );
    vault.unsuppress_rule("Müller", "cat-groceries").unwrap();
    vault.clear_setting("threshold").unwrap();
    assert!(vault.suppressed_rules().unwrap().is_empty());
    assert!(vault.settings().unwrap().is_empty());
}

#[test]
fn recurring_overrides_are_replaced_and_cleared() {
    let test = TestVault::new();
    let set = |key, label, hidden| {
        test.vault
            .set_recurring_override(key, label, hidden)
            .unwrap();
    };
    set("SATURN", Some("Apple Care Plus"), false);
    set("KARTE", None, true);
    set("SATURN", Some("AppleCare"), false);
    let test = test.reopen();
    let overrides = test.vault.recurring_overrides().unwrap();
    assert_eq!(overrides["SATURN"].label.as_deref(), Some("AppleCare"));
    assert!(!overrides["SATURN"].hidden);
    assert!(overrides["KARTE"].hidden);

    test.vault.clear_recurring_override("SATURN").unwrap();
    let left = test.vault.recurring_overrides().unwrap();
    assert_eq!(left.into_keys().collect::<Vec<_>>(), ["KARTE"]);
}

#[test]
fn manual_series_can_be_added_edited_and_deleted() {
    let test = TestVault::new();
    let series = NewManualRecurring {
        label: "Apple Care Plus",
        category_id: Some("cat-subscriptions"),
        cadence: Cadence::Monthly,
        amount_cents: -1290,
        next_date: date(2026, 8, 15),
    };
    let id = test.vault.add_manual_recurring(&series).unwrap();
    let test = test.reopen();
    let vault = &test.vault;
    let added = vault.manual_recurring().unwrap().remove(0);
    assert_eq!(added.label, "Apple Care Plus");
    assert_eq!(added.category_id.as_deref(), Some("cat-subscriptions"));
    assert_eq!(added.next_date, date(2026, 8, 15));

    let edited = NewManualRecurring {
        category_id: None,
        cadence: Cadence::Yearly,
        amount_cents: -12_900,
        next_date: date(2027, 1, 1),
        ..series
    };
    vault.update_manual_recurring(&id, &edited).unwrap();
    let stored = vault.manual_recurring().unwrap().remove(0);
    assert_eq!(stored.cadence, Cadence::Yearly);
    assert_eq!(stored.category_id, None);
    assert_eq!(stored.amount_cents, -12_900);
    assert_eq!(stored.next_date, date(2027, 1, 1));

    vault.delete_manual_recurring(&id).unwrap();
    assert!(vault.manual_recurring().unwrap().is_empty());
}
