//! The transaction list: sorting, filters, bulk assignment and CSV export.

use super::{Language, text};
use vault_protocol::SortOrder;

// Sorting
text!(sort_prefix, "Sort", "Sortierung");
pub(crate) fn sort_label(language: Language, order: SortOrder) -> &'static str {
    match order {
        SortOrder::NewestFirst => language.pick("Newest first", "Neueste zuerst"),
        SortOrder::OldestFirst => language.pick("Oldest first", "Älteste zuerst"),
        SortOrder::HighestAmount => language.pick("Amount ↓", "Betrag ↓"),
        SortOrder::LowestAmount => language.pick("Amount ↑", "Betrag ↑"),
    }
}

// Amount / date range filters
text!(more_filters, "Amount & date", "Betrag & Datum");
text!(more_filters_active, "Amount & date •", "Betrag & Datum •");
text!(amount_range_label, "Amount", "Betrag");
text!(date_range_label, "Date", "Datum");
text!(min_placeholder, "min", "min");
text!(max_placeholder, "max", "max");
text!(date_placeholder, "dd.mm.yyyy", "tt.mm.jjjj");

// Inspector gutter
text!(
    select_transaction_hint,
    "Select a transaction to see its details and set its category.",
    "Wähle einen Umsatz, um Details zu sehen und die Kategorie zu setzen."
);

// Multi-select / bulk assignment
text!(selected_count(n: usize), "{n} selected", "{n} ausgewählt");
text!(category_prefix_short, "Set", "Setzen");
text!(assign_category, "Category…", "Kategorie…");
text!(
    select_all_matching,
    "Select all matching",
    "Alle passenden auswählen"
);
text!(clear_selection, "Clear", "Aufheben");
text!(
    mixed_sign_note,
    "Mixed credits and debits — only transfer categories fit every selected row.",
    "Ein- und Ausgänge gemischt — nur Umbuchungs-Kategorien passen zu allen ausgewählten Zeilen."
);
text!(
    no_common_category,
    "No category fits every selected transaction.",
    "Keine Kategorie passt zu allen ausgewählten Umsätzen."
);
text!(
    bulk_assigned(n: usize, category: &str),
    "{n} transaction(s) set to \"{category}\" (manual; no rule learned).",
    "{n} Umsatz/Umsätze auf „{category}“ gesetzt (manuell; keine Regel gelernt)."
);
text!(
    bulk_undone(n: usize),
    "Undone — {n} transaction(s) restored.",
    "Rückgängig gemacht — {n} Umsatz/Umsätze wiederhergestellt."
);

// CSV export
text!(export_csv_button, "Export CSV", "CSV exportieren");
text!(
    export_csv_dialog_title,
    "Export transactions as CSV",
    "Umsätze als CSV exportieren"
);
text!(
    exported_rows(n: usize, file: &str),
    "Exported {n} transaction(s) to {file}.",
    "{n} Umsatz/Umsätze nach {file} exportiert."
);
text!(
    export_failed(message: &str),
    "Export failed: {message}",
    "Export fehlgeschlagen: {message}"
);
/// The CSV column titles, in the order the export writes them.
pub(crate) const fn export_columns(language: Language) -> [&'static str; 8] {
    match language {
        Language::En => [
            "Booking date",
            "Value date",
            "Account",
            "Counterparty",
            "Purpose",
            "Type",
            "Amount",
            "Category",
        ],
        Language::De => [
            "Buchungsdatum",
            "Wertstellung",
            "Konto",
            "Zahlungspartner",
            "Verwendungszweck",
            "Art",
            "Betrag",
            "Kategorie",
        ],
    }
}
