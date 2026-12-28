//! Strings the Kotlin app did not have: names of icon buttons and what the web page needs.

use super::{Language, text};

text!(theme_system, "Theme: system", "Darstellung: System");
text!(theme_light, "Theme: light", "Darstellung: hell");
text!(theme_dark, "Theme: dark", "Darstellung: dunkel");
text!(close_vault, "Close vault", "Vault schließen");
text!(close, "Close", "Schließen");
text!(navigation, "Navigation", "Navigation");
text!(notifications, "Notifications", "Benachrichtigungen");
text!(invalid_date, "Not a valid date", "Kein gültiges Datum");
text!(invalid_amount, "Not a valid amount", "Kein gültiger Betrag");
text!(
    forget_vault(name: &str),
    "Remove {name} from the list",
    "{name} aus der Liste entfernen"
);
text!(
    without_category(count: usize),
    "{count} without a category",
    "{count} ohne Kategorie"
);
text!(clear_search, "Clear search", "Suche leeren");
text!(type_to_search, "Type to search", "Tippen zum Suchen");
text!(nothing_found, "Nothing found", "Nichts gefunden");
