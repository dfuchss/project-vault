//! Dialogs: profiles, categories, adding an account and the import review.

use super::{Language, text};
use crate::format;
use vault_protocol::{AccountType, Bank, CategoryKind};

// Profiles
text!(add_profile_title, "Add profile", "Profil hinzufügen");
text!(
    manage_profiles_title,
    "Manage profiles",
    "Profile verwalten"
);
text!(
    delete_profile_title(name: &str),
    "Delete profile “{name}”?",
    "Profil „{name}“ löschen?"
);
text!(
    delete_profile_no_accounts,
    "This profile owns no accounts. It will be removed.",
    "Diesem Profil gehören keine Konten. Es wird entfernt."
);
text!(
    delete_profile_body(accounts: usize),
    "It will be removed as an owner from {accounts} account(s); those accounts and their data stay.",
    "Es wird als Inhaber von {accounts} Konto/Konten entfernt; diese Konten und ihre Daten bleiben erhalten."
);
text!(
    owners_of_title(account_name: &str),
    "Owners of “{account_name}”",
    "Inhaber von „{account_name}“"
);
text!(
    no_profiles_add_first,
    "No profiles yet — add one first, then assign it here.",
    "Noch keine Profile — lege zuerst eins an und weise es dann hier zu."
);
text!(
    tick_owners,
    "Tick everyone who owns this account (joint = several).",
    "Markiere alle, denen dieses Konto gehört (gemeinsam = mehrere)."
);

text!(edit_profile(name: &str), "Edit {name}", "{name} bearbeiten");
text!(
    delete_profile(name: &str),
    "Delete {name}",
    "{name} löschen"
);
text!(
    accounts_owned(count: usize),
    "Accounts: {count}",
    "Konten: {count}"
);

// Categories
text!(new_category_title, "New category", "Neue Kategorie");
text!(edit_category_title, "Edit category", "Kategorie bearbeiten");
text!(new_category_button, "New category", "Neue Kategorie");
text!(kind_prefix, "Kind", "Art");
text!(
    keywords_optional,
    "Keywords (optional)",
    "Schlüsselwörter (optional)"
);
text!(keywords, "Keywords", "Schlüsselwörter");
text!(
    keywords_add_help,
    "Comma-separated. Transactions containing one auto-match this category.",
    "Kommagetrennt. Umsätze, die eines enthalten, passen automatisch zu dieser Kategorie."
);
text!(
    keywords_edit_help,
    "Comma-separated. Replaces this category's current keywords.",
    "Kommagetrennt. Ersetzt die aktuellen Schlüsselwörter dieser Kategorie."
);
text!(
    manage_categories_title,
    "Manage categories",
    "Kategorien verwalten"
);
text!(
    delete_category_title(name: &str),
    "Delete category “{name}”?",
    "Kategorie „{name}“ löschen?"
);
text!(
    delete_category_body,
    "Transactions in this category become uncategorized and its learned rules are removed. This can't be undone.",
    "Umsätze in dieser Kategorie werden nicht mehr kategorisiert und ihre gelernten Regeln entfernt. Das kann nicht rückgängig gemacht werden."
);
text!(
    disable_category_title(name: &str),
    "Disable “{name}”?",
    "„{name}“ deaktivieren?"
);
pub(crate) fn disable_category_body(language: Language, count: usize) -> String {
    let plural = if count == 1 { "" } else { "s" };
    let number = format::count(count);
    match language {
        Language::En => format!(
            "{number} transaction{plural} in this category will be reassigned to Sonstiges, and it \
             will be hidden from the pickers and suggestions. You can re-enable it later."
        ),
        Language::De => format!(
            "{number} Umsatz/Umsätze in dieser Kategorie werden Sonstiges zugewiesen und die \
             Kategorie wird aus Auswahl und Vorschlägen ausgeblendet. Du kannst sie später \
             wieder aktivieren."
        ),
    }
}
text!(
    category_manager_help,
    "Add categories with optional keywords, or disable expense categories you don't use — disabled ones are hidden from the pickers and suggestions, and their transactions move to Sonstiges. You can re-enable them anytime.",
    "Füge Kategorien mit optionalen Schlüsselwörtern hinzu oder deaktiviere nicht genutzte Ausgabenkategorien — deaktivierte werden aus Auswahl und Vorschlägen ausgeblendet und ihre Umsätze zu Sonstiges verschoben. Jederzeit wieder aktivierbar."
);
pub(crate) fn kind_label(language: Language, kind: CategoryKind) -> &'static str {
    match kind {
        CategoryKind::Income => language.pick("Income", "Einnahmen"),
        CategoryKind::Expense => language.pick("Expenses", "Ausgaben"),
        CategoryKind::Transfer => language.pick("Transfers", "Umbuchungen"),
    }
}
text!(
    affected(what: &str),
    "Affected: {what}",
    "Betroffen: {what}"
);
pub(crate) fn category_transactions(language: Language, count: usize) -> String {
    let noun = match count {
        1 => language.pick("transaction", "Umsatz"),
        _ => language.pick("transactions", "Umsätze"),
    };
    format!("{} {noun}", format::count(count))
}
text!(status_disabled, "Disabled", "Deaktiviert");
text!(status_built_in, "Built-in", "Vorgegeben");

// Add account
text!(add_account_title, "Add account", "Konto hinzufügen");
text!(type_prefix, "Type", "Typ");
text!(bank_prefix, "Bank", "Bank");
text!(iban_optional, "IBAN (optional)", "IBAN (optional)");
text!(
    owners_joint,
    "Owners (joint = several)",
    "Inhaber (gemeinsam = mehrere)"
);
/// What the chosen combination can import; only supported combinations are offered.
pub(crate) fn import_hint(language: Language, bank: Bank, account_type: AccountType) -> String {
    let (pdf, csv) = match account_type {
        AccountType::Giro | AccountType::Tagesgeld => ("Kontoauszug", "Umsatzliste"),
        AccountType::Kreditkarte => ("Kreditkartenabrechnung", "Umsatzliste"),
        AccountType::Depot => ("Depotauszug", "Depotübersicht"),
    };
    let or = language.pick("or", "oder");
    format!(
        "Import: {} {pdf} (PDF) {or} {csv} (CSV)",
        bank.display_name()
    )
}

/// The names of the German products, in both languages.
pub(crate) const fn account_type_label(account_type: AccountType) -> &'static str {
    match account_type {
        AccountType::Giro => "Girokonto",
        AccountType::Tagesgeld => "Tagesgeld",
        AccountType::Depot => "Depot",
        AccountType::Kreditkarte => "Kreditkarte",
    }
}

// Import review
text!(files_left_out, "Left out", "Ausgelassen");
text!(review_import_title, "Review import", "Import prüfen");
text!(
    review_import_multi_title(files: usize),
    "Review import · {files} files",
    "Import prüfen · {files} Dateien"
);
text!(
    items_across_files(items: usize, files: usize),
    "{items} items across {files} files",
    "{items} Einträge in {files} Dateien"
);
text!(
    files_label(files: usize),
    "{files} files",
    "{files} Dateien"
);
text!(
    does_not_reconcile_importable,
    "Does not reconcile (may be incomplete/redacted) — you can still import.",
    "Stimmt nicht überein (evtl. unvollständig/geschwärzt) — Import trotzdem möglich."
);
text!(
    balance_not_verifiable,
    "Balance not verifiable from this export (no opening balance) — safe to import.",
    "Saldo aus diesem Export nicht prüfbar (kein Anfangssaldo) — Import unbedenklich."
);
