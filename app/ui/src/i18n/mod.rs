//! All texts of the UI in English and German, one module per screen. A text is a function of the
//! [`Language`]; read the language from [`use_language`] inside the view closure, so that the
//! text follows a switch at once. German banking terms (Girokonto, Depot, Umsatzliste, …) stay in
//! both languages on purpose.

// The texts of the Kotlin app were ported as a whole, before the screens that show them.
#![allow(dead_code)]

pub(crate) mod account_detail;
pub(crate) mod classification;
pub(crate) mod common;
pub(crate) mod dashboard;
pub(crate) mod dialogs;
pub(crate) mod errors;
pub(crate) mod import_service;
pub(crate) mod main_screen;
pub(crate) mod review;
pub(crate) mod shell;
pub(crate) mod transactions;

use leptos::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    En,
    De,
}

impl Language {
    /// The language tag for the `lang` attribute of the page.
    pub(crate) const fn tag(self) -> &'static str {
        self.pick("en", "de")
    }

    pub(crate) const fn next(self) -> Self {
        match self {
            Self::En => Self::De,
            Self::De => Self::En,
        }
    }

    pub(crate) const fn pick(self, english: &'static str, german: &'static str) -> &'static str {
        match self {
            Self::En => english,
            Self::De => german,
        }
    }
}

/// The language the UI is shown in. English outside the app's context, as in tests.
pub(crate) fn use_language() -> Signal<Language> {
    use_context().unwrap_or_else(|| Signal::stored(Language::En))
}

/// Defines a text as a function: `text!(save, "Save", "Speichern");`, or with parameters that the
/// texts name: `text!(selected(n: usize), "{n} selected", "{n} ausgewählt");`.
macro_rules! text {
    ($name:ident, $english:literal, $german:literal $(,)?) => {
        pub(crate) const fn $name(language: Language) -> &'static str {
            language.pick($english, $german)
        }
    };
    ($name:ident($($parameter:ident: $type:ty),+), $english:literal, $german:literal $(,)?) => {
        pub(crate) fn $name(language: Language, $($parameter: $type),+) -> String {
            match language {
                Language::En => format!($english),
                Language::De => format!($german),
            }
        }
    };
}
use text;

#[cfg(test)]
mod tests {
    use super::*;
    use vault_protocol::{AccountType, Bank};

    #[test]
    fn texts_follow_the_language_and_fill_in_their_parameters() {
        assert_eq!(common::save(Language::De), "Speichern");
        assert_eq!(
            main_screen::import_result(Language::En, 3, "a.pdf", 2, 1),
            "Imported 3 item(s) from a.pdf; 2 categorized, 1 to review."
        );
        assert_eq!(
            main_screen::delete_account_body(Language::En, "Giro"),
            "Delete \"Giro\" and all its transactions, holdings and import history? This can't be undone."
        );
        assert_eq!(
            dashboard::candidate_subtitle(Language::De, 4, "01.02.2026"),
            "4× · zuletzt 01.02.2026"
        );
    }

    #[test]
    fn texts_with_a_choice_match_the_kotlin_app() {
        use Language::{De, En};
        assert_eq!(
            main_screen::reading_statements(En, 1),
            "Reading 1 statement…"
        );
        assert_eq!(main_screen::reading_statements(De, 2), "Lese 2 Auszüge…");
        assert_eq!(review::review_nav(De, 0), "Prüfen");
        assert_eq!(review::review_nav(En, 7), "Review (7)");
        assert_eq!(
            account_detail::quotes_refreshed(En, 3, 1, "5 €"),
            "3 position(s) repriced, 1 kept from the statement · 5 €"
        );
        assert_eq!(
            account_detail::quotes_refreshed(De, 3, 0, "5 €"),
            "3 Position(en) neu bewertet · 5 €"
        );
        assert_eq!(
            dialogs::import_hint(De, Bank::Ing, AccountType::Depot),
            "Import: ING Depotauszug (PDF) oder Depotübersicht (CSV)"
        );
    }
}
