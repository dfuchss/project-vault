//! The account: header, list, inspector, import history and depot.

use super::{Language, text};

text!(balance_label, "Balance", "Kontostand");
text!(portfolio_value_label, "Portfolio value", "Depotwert");
text!(
    import_statement_button,
    "Import statement…",
    "Auszug importieren…"
);
text!(
    history_button(count: usize),
    "History ({count})",
    "Verlauf ({count})"
);
text!(
    transactions_header(count_label: &str),
    "Transactions ({count_label})",
    "Umsätze ({count_label})"
);
text!(
    count_of(shown: usize, total: usize),
    "{shown} of {total}",
    "{shown} von {total}"
);
text!(
    categorize_n(n: usize),
    "Categorize {n}",
    "{n} kategorisieren"
);
text!(
    no_transactions_import,
    "No transactions yet. Import a statement.",
    "Noch keine Umsätze. Importiere einen Auszug."
);
text!(
    no_transactions_match_filter,
    "No transactions match the filter.",
    "Keine Umsätze passen zum Filter."
);
text!(assign_owner, "+ Assign owner", "+ Inhaber zuweisen");
text!(value_date_short, "Value", "Wert");
text!(filter_all, "All", "Alle");
text!(filter_uncategorized, "Uncategorized", "Nicht kategorisiert");
text!(filter_to_review, "To review", "Zu prüfen");
text!(filter_category, "Category", "Kategorie");
text!(filter_any_time, "Any time", "Beliebiger Zeitraum");
text!(
    search_placeholder,
    "Search counterparty or purpose",
    "Zahlungspartner oder Verwendungszweck suchen"
);
text!(account_label, "Account", "Konto");
text!(transaction, "Transaction", "Umsatz");
text!(booking_date, "Booking date", "Buchungsdatum");
text!(value_date, "Value date", "Wertstellung");
text!(transaction_type, "Type", "Art");
text!(category, "Category", "Kategorie");
text!(uncategorized, "Uncategorized", "Nicht kategorisiert");
text!(
    manage_categories_menu,
    "Manage categories…",
    "Kategorien verwalten…"
);
text!(suggested, "Suggested", "Vorschlag");
text!(purpose, "Purpose", "Verwendungszweck");
text!(origin, "Origin", "Herkunft");
text!(source, "Source", "Quelle");
text!(statement, "Statement", "Auszug");
text!(period, "Period", "Zeitraum");
text!(imported, "Imported", "Importiert");
text!(balance_check, "Balance check", "Saldoprüfung");
text!(import_history_title, "Import history", "Importverlauf");
text!(
    nothing_imported_yet,
    "Nothing imported yet.",
    "Noch nichts importiert."
);
text!(
    imported_at(when: &str),
    "imported {when}",
    "importiert {when}"
);
text!(
    statement_number(number: &str),
    "Statement {number}",
    "Auszug {number}"
);
pub(crate) fn entry_count(language: Language, count: usize) -> String {
    match (language, count) {
        (Language::En, 1) => "1 entry".to_owned(),
        (Language::En, _) => format!("{count} entries"),
        (Language::De, 1) => "1 Eintrag".to_owned(),
        (Language::De, _) => format!("{count} Einträge"),
    }
}
text!(check_passed, "reconciles", "stimmt überein");
text!(check_failed, "does not reconcile", "stimmt nicht überein");
text!(check_not_verifiable, "not verifiable", "nicht prüfbar");
text!(live_prices, "live prices", "Live-Kurse");
text!(
    undo_import_of(source: &str),
    "Undo the import of {source}",
    "Import von {source} rückgängig machen"
);
text!(delete_account, "Delete account", "Konto löschen");
text!(edit_owners, "Edit owners", "Inhaber bearbeiten");
text!(
    drop_statements_here(account: &str),
    "Drop statements to import them into {account}",
    "Auszüge loslassen, um sie in {account} zu importieren"
);
text!(
    account_not_loaded,
    "The account could not be loaded.",
    "Das Konto konnte nicht geladen werden."
);
text!(try_again, "Try again", "Erneut versuchen");
text!(holdings, "Holdings", "Bestände");
text!(snapshot_prefix, "Snapshot", "Stand");
text!(
    no_holdings_import,
    "No holdings yet. Import a Depotauszug.",
    "Noch keine Bestände. Importiere einen Depotauszug."
);
text!(security_column, "Security", "Wertpapier");
text!(quantity_column, "Quantity", "Stück");
text!(price_column, "Price", "Kurs");
text!(value_column, "Value", "Wert");
text!(
    live_snapshot_label(date: &str),
    "{date} (live)",
    "{date} (live)"
);
text!(
    enable_live_quotes_title,
    "Enable live prices?",
    "Live-Kurse aktivieren?"
);
text!(
    enable_live_quotes_body,
    "Project Vault will send the ISINs of this depot's holdings to Börse Frankfurt to look up current prices. Amounts, quantities, security names and account data never leave your device.\n\nPrices are only fetched when you press refresh — there is no background or automatic update. Each refresh is stored as its own dated snapshot that you can delete again at any time.",
    "Project Vault sendet die ISINs der Bestände dieses Depots an die Börse Frankfurt, um aktuelle Kurse abzurufen. Beträge, Stückzahlen, Wertpapiernamen und Kontodaten verlassen dein Gerät nicht.\n\nKurse werden nur abgerufen, wenn du auf Aktualisieren drückst — es gibt keine automatische Aktualisierung im Hintergrund. Jede Aktualisierung wird als eigener, datierter Stand gespeichert, den du jederzeit wieder löschen kannst."
);
text!(refresh_prices, "Refresh prices", "Kurse aktualisieren");
text!(
    disable_live_quotes,
    "Turn off live prices",
    "Live-Kurse ausschalten"
);
text!(from_the_statement, "from the statement", "aus dem Auszug");
text!(total, "Total", "Gesamt");
text!(enable_live_quotes_confirm, "Enable", "Aktivieren");
text!(
    fetching_quotes,
    "Fetching current prices…",
    "Aktuelle Kurse werden abgerufen…"
);
pub(crate) fn quotes_refreshed(
    language: Language,
    repriced: usize,
    carried: usize,
    total: &str,
) -> String {
    let kept = match (carried, language) {
        (0, _) => String::new(),
        (_, Language::En) => format!(", {carried} kept from the statement"),
        (_, Language::De) => format!(", {carried} aus dem Auszug übernommen"),
    };
    match language {
        Language::En => format!("{repriced} position(s) repriced{kept} · {total}"),
        Language::De => format!("{repriced} Position(en) neu bewertet{kept} · {total}"),
    }
}
text!(
    quotes_no_statement,
    "Import a Depotauszug first — live prices reprice the positions it lists.",
    "Importiere zuerst einen Depotauszug — Live-Kurse bewerten dessen Positionen neu."
);
text!(
    quotes_statement_today,
    "A statement is already dated today; it is kept rather than overwritten.",
    "Für heute liegt bereits ein Auszug vor; er wird nicht überschrieben."
);
text!(
    quotes_unavailable,
    "No prices available right now — nothing was changed.",
    "Derzeit keine Kurse verfügbar — es wurde nichts geändert."
);
text!(
    quotes_superseded,
    "The Depot changed while the prices were fetched, so they were dropped. Try again.",
    "Das Depot hat sich während des Abrufs geändert, daher wurden die Kurse verworfen. Versuche es erneut."
);
text!(close, "Close", "Schließen");
