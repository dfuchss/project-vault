//! Import previews and warnings.

use super::{Language, text};
use crate::format;
use vault_protocol::{Bank, ImportFailure, ImportWarning, StatementKind};

pub(crate) fn transactions_count(language: Language, n: usize) -> String {
    match (language, n) {
        (Language::En, 1) => "1 transaction".to_owned(),
        (Language::En, _) => format!("{n} transactions"),
        (Language::De, 1) => "1 Umsatz".to_owned(),
        (Language::De, _) => format!("{n} Umsätze"),
    }
}
text!(
    new_vs_imported(new_count: usize, duplicates: usize),
    "{new_count} new, {duplicates} already imported",
    "{new_count} neu, {duplicates} bereits importiert"
);
pub(crate) fn holdings_count(language: Language, n: usize) -> String {
    match (language, n) {
        (Language::En, 1) => "1 holding".to_owned(),
        (Language::En, _) => format!("{n} holdings"),
        (Language::De, 1) => "1 Bestand".to_owned(),
        (Language::De, _) => format!("{n} Bestände"),
    }
}
text!(already_imported, "already imported", "bereits importiert");
text!(
    period(first: &str, last: &str),
    "{first} to {last}",
    "{first} bis {last}"
);
text!(
    snapshot_exists_replace(date: &str),
    "A snapshot for {date} already exists and will be replaced.",
    "Für {date} existiert bereits ein Stand und wird ersetzt."
);
text!(
    all_duplicates(n: usize),
    "Already imported: all {n} transactions are duplicates (nothing new to add).",
    "Bereits importiert: alle {n} Umsätze sind Duplikate (nichts Neues hinzuzufügen)."
);
text!(
    iban_mismatch(account_iban: &str, statement_iban: &str),
    "IBAN does not match: account {account_iban} vs statement {statement_iban}",
    "IBAN stimmt nicht überein: Konto {account_iban} vs. Auszug {statement_iban}"
);
text!(
    bank_mismatch(account_bank: &str, statement_bank: &str),
    "Bank does not match: account \"{account_bank}\" vs statement \"{statement_bank}\"",
    "Bank stimmt nicht überein: Konto „{account_bank}“ vs. Auszug „{statement_bank}“"
);

/// Something to look at before importing a file.
pub(crate) fn warning(language: Language, warning: &ImportWarning) -> String {
    match warning {
        ImportWarning::IbanMismatch { account, statement } => {
            iban_mismatch(language, account, statement)
        }
        ImportWarning::BankMismatch { account, statement } => {
            bank_mismatch(language, account, statement)
        }
        ImportWarning::NothingNew { transactions } => all_duplicates(language, *transactions),
        ImportWarning::ReplacesSnapshot { date } => {
            snapshot_exists_replace(language, &format::date(*date))
        }
    }
}

text!(
    password_protected,
    "The file is protected by a password. Save it without one and try again.",
    "Die Datei ist mit einem Passwort geschützt. Speichere sie ohne Passwort und versuche es erneut."
);
text!(
    unsupported,
    "Not a statement or export that this account can import.",
    "Kein Auszug oder Export, den dieses Konto importieren kann."
);
text!(
    unreadable(detail: &str),
    "The file cannot be read: {detail}",
    "Die Datei kann nicht gelesen werden: {detail}"
);
text!(
    malformed(detail: &str),
    "The statement has content that cannot be read: {detail}",
    "Der Auszug enthält nicht lesbare Angaben: {detail}"
);
text!(
    wrong_bank(found: &str, expected: &str),
    "This is a {found} statement, but the account is held at {expected}. Import it into a matching account.",
    "Das ist ein Auszug der {found}, das Konto liegt aber bei: {expected}. Importiere ihn in ein passendes Konto."
);
text!(
    wrong_kind(found: &str, accepted: &str),
    "This is a statement for a {found}, but the account accepts: {accepted}. Import it into a matching account.",
    "Das ist ein Auszug für: {found}. Dieses Konto nimmt an: {accepted}. Importiere ihn in ein passendes Konto."
);

const fn statement_kind(kind: StatementKind) -> &'static str {
    match kind {
        StatementKind::Giro => "Girokonto / Tagesgeld",
        StatementKind::CreditCard => "Kreditkarte",
        StatementKind::Depot => "Depot",
    }
}

/// Why a file is left out of the import.
pub(crate) fn failure(language: Language, reason: &ImportFailure) -> String {
    match reason {
        ImportFailure::Unreadable { detail } => unreadable(language, detail),
        ImportFailure::PasswordProtected => password_protected(language).to_owned(),
        ImportFailure::Unsupported => unsupported(language).to_owned(),
        ImportFailure::WrongBank { found, expected } => {
            let expected: Vec<_> = expected.iter().copied().map(Bank::display_name).collect();
            wrong_bank(language, found.display_name(), &expected.join(", "))
        }
        ImportFailure::WrongKind { found, accepted } => {
            let accepted: Vec<_> = accepted.iter().copied().map(statement_kind).collect();
            wrong_kind(language, statement_kind(*found), &accepted.join(", "))
        }
        ImportFailure::Malformed { detail } => malformed(language, detail),
    }
}
