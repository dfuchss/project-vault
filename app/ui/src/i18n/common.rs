//! Generic actions, the vault picker, the top bar and the sidebar.

use super::{Language, text};

// Generic actions / labels
text!(add, "Add", "Hinzufügen");
text!(add_short, "+ Add", "+ Neu");
text!(cancel, "Cancel", "Abbrechen");
text!(save, "Save", "Speichern");
text!(delete, "Delete", "Löschen");
text!(done, "Done", "Fertig");
text!(remove, "Remove", "Entfernen");
text!(edit, "Edit", "Bearbeiten");
text!(enable, "Enable", "Aktivieren");
text!(disable, "Disable", "Deaktivieren");
text!(import_action, "Import", "Importieren");
text!(import_all, "Import all", "Alle importieren");
text!(accept, "Accept", "Übernehmen");
text!(dismiss, "Dismiss", "Verwerfen");
text!(reset, "Reset", "Zurücksetzen");
text!(back, "Back", "Zurück");
text!(manage, "Manage", "Verwalten");
text!(forget, "Forget", "Entfernen");
text!(undo, "Undo", "Rückgängig");
text!(name, "Name", "Name");
text!(colour, "Colour", "Farbe");
text!(none, "None", "Keine");
text!(all, "All", "Alle");

// Vault picker
text!(
    vault_tagline,
    "Local-first personal finance. Your data stays on your machine.",
    "Lokale Finanzverwaltung. Deine Daten bleiben auf deinem Gerät."
);
text!(create_vault, "Create vault", "Vault erstellen");
text!(open_vault, "Open vault", "Vault öffnen");
text!(open_ellipsis, "Open…", "Öffnen…");
text!(recent, "RECENT", "ZULETZT");
text!(missing, "missing", "fehlt");
text!(
    vault_not_found(name: &str),
    "Vault not found: {name}",
    "Vault nicht gefunden: {name}"
);

// Top bar / navigation
text!(overview, "Overview", "Übersicht");
text!(
    switch_language_tooltip,
    "Switch language",
    "Sprache wechseln"
);

// Sidebar sections
text!(profiles, "Profiles", "Profile");
text!(accounts, "Accounts", "Konten");
text!(no_profiles_short, "No profiles.", "Keine Profile.");
text!(no_accounts_short, "No accounts.", "Keine Konten.");
text!(no_profiles_title, "No profiles yet", "Noch keine Profile");
text!(
    no_profiles_body,
    "Add people (e.g. household members) to filter accounts by owner and mark joint accounts.",
    "Füge Personen (z. B. Haushaltsmitglieder) hinzu, um Konten nach Inhaber zu filtern und Gemeinschaftskonten zu kennzeichnen."
);
text!(add_profile_action, "+ Add profile", "+ Profil hinzufügen");
text!(no_accounts_title, "No accounts yet", "Noch keine Konten");
text!(
    no_accounts_for_profile_title,
    "No accounts for this profile",
    "Keine Konten für dieses Profil"
);
text!(
    add_account_body,
    "Add a Girokonto, Kreditkarte or Depot, then import a statement (PDF or CSV).",
    "Füge ein Girokonto, eine Kreditkarte oder ein Depot hinzu und importiere dann einen Auszug (PDF oder CSV)."
);
text!(
    no_accounts_for_profile_body,
    "This profile doesn't own any accounts. Pick “All” to see every account.",
    "Diesem Profil gehören keine Konten. Wähle „Alle“, um alle Konten zu sehen."
);
text!(add_account_action, "+ Add account", "+ Konto hinzufügen");
