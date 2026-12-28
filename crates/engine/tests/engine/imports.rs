use std::{fmt::Write, path::PathBuf};

use vault_protocol::{
    AccountType, Bank, CommandError, ImportFailure, ImportReview, ImportWarning, NewAccountInput,
    PreviewContent, StatementCheck, StatementKind,
};

use crate::support::TestEngine;

fn add_account(test: &TestEngine, bank: Bank, account_type: AccountType) -> String {
    let input = NewAccountInput {
        name: "Konto".to_owned(),
        bank,
        account_type,
        iban: String::new(),
        owner_ids: Vec::new(),
    };
    test.engine.add_account(&input).unwrap()
}

/// A DKB export with rows of date, amount and counterparty; a credit has a positive amount.
fn giro_csv(test: &TestEngine, name: &str, rows: &[(&str, &str, &str)]) -> PathBuf {
    let mut text = "\"Girokonto\";\"DE00000000000000000000\"\n\n\
        \"Kontostand vom 07.08.2026:\";\"0,00 €\"\n\n\
        \"Buchungsdatum\";\"Wertstellung\";\"Status\";\"Zahlungspflichtige*r\";\
        \"Zahlungsempfänger*in\";\"Verwendungszweck\";\"Umsatztyp\";\"IBAN\";\"Betrag (€)\";\
        \"Gläubiger-ID\";\"Mandatsreferenz\";\"Kundenreferenz\""
        .to_owned();
    for (date, amount, party) in rows {
        let (payer, payee, direction) = if amount.starts_with('-') {
            ("Max Muster", *party, "Ausgang")
        } else {
            (*party, "Max Muster", "Eingang")
        };
        write!(
            text,
            "\n\"{date}\";\"{date}\";\"Gebucht\";\"{payer}\";\"{payee}\";\"Zweck\";\
             \"{direction}\";\"DE00\";\"{amount}\";\"\";\"\";\"\""
        )
        .unwrap();
    }
    let path = test.file(name);
    std::fs::write(&path, text).unwrap();
    path
}

fn review(test: &TestEngine, account: &str, path: PathBuf) -> ImportReview {
    test.engine
        .review_import(account, &[path], &|_| ())
        .unwrap()
}

fn duplicates(review: &ImportReview) -> Vec<bool> {
    match &review.files[0].content {
        PreviewContent::Transactions { rows, duplicates } => {
            let flags: Vec<bool> = rows.iter().map(|row| row.is_duplicate).collect();
            assert_eq!(flags.iter().filter(|flag| **flag).count(), *duplicates);
            flags
        }
        PreviewContent::Depot { .. } => panic!("a Depot"),
    }
}

#[test]
fn differently_worded_exports_of_the_same_rows_are_stored_once() {
    let test = TestEngine::new();
    let account = add_account(&test, Bank::Dkb, AccountType::Giro);
    let first = giro_csv(
        &test,
        "first.csv",
        &[
            ("07.08.26", "-27,84", "Muster Supermarkt REWE"),
            ("06.08.26", "-58,10", "Muster GmbH"),
            ("01.08.26", "3.150,00", "Muster Lohn"),
        ],
    );
    let reviewed = review(&test, &account, first.clone());
    assert_eq!(duplicates(&reviewed), [false; 3]);
    let file = &reviewed.files[0];
    assert_eq!(file.source_name, "first.csv");
    assert_eq!(file.check, StatementCheck::NotVerifiable);
    assert_eq!(file.warnings, []);
    let outcome = test.engine.commit_import(reviewed.id, &|_| ()).unwrap();
    assert_eq!(outcome.stored, 3);
    assert_eq!(outcome.classification.committed, 2);
    assert_eq!(
        test.category_of("Supermarkt").as_deref(),
        Some("cat-groceries")
    );

    let second = giro_csv(
        &test,
        "second.csv",
        &[
            ("07.08.26", "-27,84", "REWE SAGT DANKE 12345"),
            ("06.08.26", "-58,10", "MUSTER GMBH BERLIN"),
            ("01.08.26", "3.150,00", "MUSTER GMBH LOHN GEHALT"),
            ("05.08.26", "-33,40", "Neuer Haendler"),
        ],
    );
    let reviewed = review(&test, &account, second);
    assert_eq!(duplicates(&reviewed), [true, true, true, false]);
    let outcome = test.engine.commit_import(reviewed.id, &|_| ()).unwrap();
    assert_eq!(outcome.stored, 1);

    let again = review(&test, &account, first);
    let warning = ImportWarning::NothingNew { transactions: 3 };
    assert_eq!(again.files[0].warnings, [warning]);
    let outcome = test.engine.commit_import(again.id, &|_| ()).unwrap();
    assert_eq!(outcome.stored, 0);
    let view = test.engine.account_view(&account).unwrap();
    assert_eq!(view.transactions.len(), 4);
    let imports = view.imports.iter();
    let imports: Vec<_> = imports
        .map(|batch| (batch.source_name.as_str(), batch.check))
        .collect();
    // A CSV export states no opening balance.
    let unverifiable = Some(StatementCheck::NotVerifiable);
    assert_eq!(
        imports,
        [("second.csv", unverifiable), ("first.csv", unverifiable)]
    );

    test.engine.delete_import(&view.imports[1].id).unwrap();
    let view = test.engine.account_view(&account).unwrap();
    assert_eq!(view.transactions.len(), 1);
}

#[test]
fn a_review_can_be_committed_once() {
    let test = TestEngine::new();
    let account = add_account(&test, Bank::Dkb, AccountType::Giro);
    let row = [("07.08.26", "-27,84", "Laden")];
    let path = giro_csv(&test, "a.csv", &row);
    let old = review(&test, &account, path.clone());
    let new = review(&test, &account, path);
    let refused = Err(CommandError::NoPendingImport);
    assert_eq!(test.engine.commit_import(old.id, &|_| ()), refused);
    assert!(test.engine.commit_import(new.id, &|_| ()).is_ok());
    assert_eq!(test.engine.commit_import(new.id, &|_| ()), refused);
}

#[test]
fn a_file_for_another_account_is_refused_with_the_reason() {
    let test = TestEngine::new();
    let csv = giro_csv(&test, "giro.csv", &[("07.08.26", "-27,84", "Laden")]);
    let other = test.file("other.csv");
    std::fs::write(&other, "a;b\n1;2").unwrap();
    let reason = |bank, account_type, path: &PathBuf| {
        let account = add_account(&test, bank, account_type);
        let reviewed = review(&test, &account, path.clone());
        assert_eq!(reviewed.files, []);
        reviewed.failures.into_iter().next().unwrap().reason
    };
    assert_eq!(
        reason(Bank::Dkb, AccountType::Kreditkarte, &csv),
        ImportFailure::WrongKind {
            found: StatementKind::Giro,
            accepted: vec![StatementKind::CreditCard],
        }
    );
    assert_eq!(
        reason(Bank::Dkb, AccountType::Giro, &other),
        ImportFailure::Unsupported
    );
    let missing = test.file("missing.csv");
    assert!(matches!(
        reason(Bank::Dkb, AccountType::Giro, &missing),
        ImportFailure::Unreadable { .. }
    ));
}
