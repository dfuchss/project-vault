//! Import previews and warnings.

use super::{Language, text};

text!(
    transactions_count(n: usize),
    "{n} transactions",
    "{n} Umsätze"
);
text!(
    new_vs_imported(new_count: usize, duplicates: usize),
    " ({new_count} new, {duplicates} already imported)",
    " ({new_count} neu, {duplicates} bereits importiert)"
);
text!(balance_reconciles, "reconciles", "stimmt überein");
text!(
    balance_not_verifiable_short,
    "not verifiable from this export",
    "aus diesem Export nicht prüfbar"
);
text!(
    balance_does_not_reconcile,
    "does NOT reconcile (review)",
    "stimmt NICHT überein (prüfen)"
);
text!(balance_word, " - balance ", " - Saldo ");
pub(crate) fn holdings_summary(language: Language, n: usize, reconciles: bool) -> String {
    match (language, reconciles) {
        (Language::En, true) => format!("{n} holdings - total reconciles"),
        (Language::En, false) => format!("{n} holdings - total does NOT reconcile (review)"),
        (Language::De, true) => format!("{n} Bestände - Gesamt stimmt überein"),
        (Language::De, false) => format!("{n} Bestände - Gesamt stimmt NICHT überein (prüfen)"),
    }
}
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
