//! The review inbox across all accounts.

use super::{Language, text};

text!(review, "Review", "Prüfen");
pub(crate) fn review_nav(language: Language, pending: usize) -> String {
    match pending {
        0 => review(language).to_owned(),
        _ => format!("{} ({pending})", review(language)),
    }
}
text!(review_pending(n: usize), "{n} to file", "{n} offen");
text!(
    review_subtitle,
    "Everything still to categorize, across all accounts you can see. Uncategorized transfers are counted as income and expense on the dashboard until they are filed.",
    "Alles noch zu Kategorisierende über alle sichtbaren Konten hinweg. Nicht kategorisierte Umbuchungen zählen in der Übersicht als Einnahme und als Ausgabe, bis sie eingeordnet sind."
);
text!(
    review_all_clear,
    "Nothing to review — every transaction has a category.",
    "Nichts zu prüfen — alle Umsätze sind kategorisiert."
);
text!(scope, "Show", "Anzeigen");
text!(scope_to_file, "To file", "Offen");
text!(scope_everything, "All transactions", "Alle Umsätze");
text!(
    not_loaded,
    "The transactions could not be loaded.",
    "Die Umsätze konnten nicht geladen werden."
);
