//! The About dialog and the updates section of the self-update library.

use super::{Language, text};
use tauri_self_update_leptos::Labels;

const APP_NAME: &str = "Project Vault";

text!(about, "About Project Vault", "Über Project Vault");
text!(
    about_with_update,
    "About Project Vault: update available",
    "Über Project Vault: Update verfügbar"
);
text!(
    version(number: &str),
    "Version {number}",
    "Version {number}"
);
text!(
    license,
    "Free software under the GNU GPL v3 or later",
    "Freie Software unter der GNU GPL v3 oder neuer"
);
text!(
    privacy,
    "Your finances stay in your vault file on this device. The app goes online only for live prices you switched on and for updates you check for.",
    "Deine Finanzen bleiben in deiner Vault-Datei auf diesem Gerät. Online geht die App nur für Live-Kurse, die du eingeschaltet hast, und für Updates, nach denen du suchst."
);
text!(
    checks_when_asked,
    "Project Vault never checks by itself. Only “Check now” asks GitHub, and downloads a newer version if there is one.",
    "Project Vault sucht nie von selbst. Nur „Jetzt prüfen“ fragt bei GitHub nach und lädt eine neuere Version, falls es eine gibt."
);
text!(source_code, "Source code on GitHub", "Quellcode auf GitHub");
text!(
    third_party_notices,
    "Third-party notices",
    "Hinweise zu Drittsoftware"
);

/// The texts of the library's updates section. Those of the switch for automatic checks stay
/// English, as this app never shows it.
pub(crate) fn update_labels(language: Language) -> Labels {
    let english = Labels::english(APP_NAME);
    match language {
        Language::En => english,
        Language::De => german(english),
    }
}

fn german(english: Labels) -> Labels {
    let text = str::to_owned;
    Labels {
        title: text("Updates"),
        status: text("Status"),
        idle: text("Noch nicht geprüft."),
        checking: text("Suche nach Updates…"),
        up_to_date: text("{app} ist aktuell."),
        available: text("{app} {version} ist verfügbar."),
        downloading_percent: text("{app} {version} wird geladen… {percent}\u{a0}%"),
        downloading: text("{app} {version} wird geladen…"),
        ready: text("{app} {version} kann installiert werden."),
        failed: text("Update fehlgeschlagen: {message}"),
        restart_and_update: text("Neu starten und aktualisieren"),
        quit_and_update: text("Beenden und aktualisieren"),
        restart_note: text(
            "{app} beendet sich, ersetzt sich durch die neue Version und startet wieder.",
        ),
        quit_note: text(
            "{app} beendet sich und ersetzt sich durch die neue Version. Öffne die App danach wieder.",
        ),
        check_now: text("Jetzt prüfen"),
        release_notes: text("Versionshinweise"),
        // The library gives the reason in English only, so this names the usual ones instead.
        manual: text(
            "{app} kann sich hier nicht selbst aktualisieren. Das geht nur in einem Ordner, in den du schreiben darfst, auf dem Mac im Ordner „Programme“. Lade neue Versionen von der Release-Seite.",
        ),
        last_failure: text("Das letzte Update wurde nicht installiert ({failure})."),
        ..english
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A text the library adds or renames must not stay English unnoticed.
    #[test]
    fn german_updates_have_german_texts() {
        let (english, german) = (update_labels(Language::En), update_labels(Language::De));
        let same = [
            (&english.title, &german.title),
            (&english.status, &german.status),
            (&english.auto_check, &german.auto_check),
        ];
        assert!(same.iter().all(|(english, german)| english == german));
        assert_ne!(english.check_now, german.check_now);
        assert_eq!(english.app_name, german.app_name);
    }
}
