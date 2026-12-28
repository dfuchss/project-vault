//! Import progress and results, and the confirmations of the main screen.

use super::{Language, text};

// Empty states / status
text!(
    add_account_to_start,
    "Add an account to get started.",
    "Füge ein Konto hinzu, um zu beginnen."
);
text!(select_account, "Select an account.", "Wähle ein Konto.");
pub(crate) fn reading_statements(language: Language, n: usize) -> String {
    match language {
        Language::En => format!("Reading {n} statement{}…", if n == 1 { "" } else { "s" }),
        Language::De => format!("Lese {n} {}…", if n == 1 { "Auszug" } else { "Auszüge" }),
    }
}
text!(
    import_failed(message: &str),
    "Import failed: {message}",
    "Import fehlgeschlagen: {message}"
);
text!(
    reclassify_failed(message: &str),
    "Re-classification failed — nothing was changed: {message}",
    "Neuklassifizierung fehlgeschlagen — nichts wurde geändert: {message}"
);
text!(
    files_skipped(n: usize),
    "{n} file(s) could not be parsed and were skipped.",
    "{n} Datei(en) konnten nicht gelesen werden und wurden übersprungen."
);
text!(categorizing, "Categorizing…", "Kategorisiere…");
text!(
    categorize_result(committed: usize, suggested: usize),
    "Applied {committed} rule match(es); {suggested} suggestion(s) to review.",
    "{committed} Regeltreffer angewendet; {suggested} Vorschlag/Vorschläge zu prüfen."
);
text!(
    importing_items(n: usize),
    "Importing {n} item(s)…",
    "Importiere {n} Eintrag/Einträge…"
);
text!(
    import_result(inserted: usize, source: &str, categorized: usize, to_review: usize),
    "Imported {inserted} item(s) from {source}; {categorized} categorized, {to_review} to review.",
    "{inserted} Eintrag/Einträge aus {source} importiert; {categorized} kategorisiert, {to_review} zu prüfen."
);
text!(
    import_statements_dialog_title,
    "Import statements (PDF or CSV) — select one or more",
    "Auszüge importieren (PDF oder CSV) — eine oder mehrere auswählen"
);

// Delete account / undo import dialogs
text!(delete_account_title, "Delete account?", "Konto löschen?");
text!(
    delete_account_body(name: &str),
    "Delete \"{name}\" and all its transactions, holdings and import history? This can't be undone.",
    "„{name}“ mit allen Umsätzen, Beständen und dem Importverlauf löschen? Das kann nicht rückgängig gemacht werden."
);
text!(
    undo_import_title,
    "Undo this import?",
    "Diesen Import rückgängig machen?"
);
text!(
    undo_import_body(source: &str, items: usize),
    "Remove \"{source}\" and the {items} item(s) it added? This can't be undone.",
    "„{source}“ und die {items} dadurch hinzugefügten Einträge entfernen? Das kann nicht rückgängig gemacht werden."
);
text!(
    removed_import(source: &str),
    "Removed import \"{source}\".",
    "Import „{source}“ entfernt."
);

// Reclassify confirmation
text!(this_category_fallback, "this category", "diese Kategorie");
text!(
    apply_to_similar_title,
    "Apply to matching transactions?",
    "Auf passende Umsätze anwenden?"
);
text!(
    apply_to_similar_intro,
    "This correction can be remembered as a rule. Check the keyword it should match on — it is only a guess at what you mean.",
    "Diese Korrektur kann als Regel gemerkt werden. Prüfe das Stichwort, auf das sie passen soll — es ist nur eine Vermutung."
);
text!(
    apply_to_similar_count(other_count: usize, category_name: &str),
    "{other_count} other transaction(s) contain it and aren't set manually — they would be set to \"{category_name}\".",
    "{other_count} weitere(r) Umsatz/Umsätze enthalten es und sind nicht manuell gesetzt — sie würden auf „{category_name}“ gesetzt."
);
text!(
    apply_to_similar_no_others(category_name: &str),
    "No other transaction contains it. The rule → \"{category_name}\" is still learned, for future imports.",
    "Kein weiterer Umsatz enthält es. Die Regel → „{category_name}“ wird trotzdem für künftige Importe gemerkt."
);
text!(
    apply_to_similar_needs_keyword,
    "Enter at least two characters.",
    "Gib mindestens zwei Zeichen ein."
);
text!(remember_rule_only, "Remember rule", "Regel merken");
text!(
    apply_to_all(total: usize),
    "Apply to all ({total})",
    "Auf alle anwenden ({total})"
);
text!(only_this_one, "Only this one", "Nur diesen");
