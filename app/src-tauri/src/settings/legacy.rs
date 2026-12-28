//! Reads the settings of app versions up to 0.5: `prefs.properties` (Java properties) and
//! `recent.txt` (one path per line).

use super::StoredSettings;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::str::Chars;
use vault_protocol::{Hint, Language, Theme};

/// The settings an old app version left in `folder`; the defaults for whatever is missing.
pub(super) fn import(folder: &Path) -> StoredSettings {
    let properties =
        fs::read(folder.join("prefs.properties")).map_or_default(|bytes| parse_properties(&bytes));
    let recent = fs::read_to_string(folder.join("recent.txt")).unwrap_or_default();
    settings_from(&properties, &recent)
}

fn settings_from(properties: &HashMap<String, String>, recent: &str) -> StoredSettings {
    let value = |key: &str| properties.get(key).map(String::as_str);
    let dismissed = |key: &str| value(key).is_some_and(|text| text == "true");
    StoredSettings {
        theme: match value("theme.mode") {
            Some("LIGHT") => Theme::Light,
            Some("DARK") => Theme::Dark,
            _ => Theme::System,
        },
        language: match value("language") {
            Some("de") => Language::De,
            _ => Language::En,
        },
        dismissed_hints: [
            ("hint.profiles.dismissed", Hint::Profiles),
            ("hint.accounts.dismissed", Hint::Accounts),
        ]
        .into_iter()
        .filter(|(key, _)| dismissed(key))
        .map(|(_, hint)| hint)
        .collect(),
        last_vault: value("last.vault.path")
            .filter(|path| !path.trim().is_empty())
            .map(PathBuf::from),
        recent_vaults: recent
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(PathBuf::from)
            .collect(),
    }
}

/// Parses a file as `java.util.Properties` writes it: ISO 8859-1, other characters as `\uXXXX`.
fn parse_properties(bytes: &[u8]) -> HashMap<String, String> {
    let text: String = bytes.iter().copied().map(char::from).collect();
    logical_lines(&text)
        .iter()
        .map(|line| split_property(line))
        .collect()
}

/// The lines without blank ones and comments, each joined with those it continues on.
fn logical_lines(text: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut continued: Option<String> = None;
    for line in text.split(['\n', '\r']) {
        let line = line.trim_start_matches([' ', '\t', '\x0c']);
        if continued.is_none() && (line.is_empty() || line.starts_with(['#', '!'])) {
            continue;
        }
        let mut whole = continued.take().unwrap_or_default();
        let backslashes = line.chars().rev().take_while(|&c| c == '\\').count();
        if backslashes % 2 == 1 {
            whole.push_str(&line[..line.len() - 1]);
            continued = Some(whole);
        } else {
            whole.push_str(line);
            lines.push(whole);
        }
    }
    lines.extend(continued);
    lines
}

/// Splits at the first unescaped `=`, `:` or white space, and resolves the escapes.
fn split_property(line: &str) -> (String, String) {
    let mut escaped = false;
    let end = line.find(|character: char| {
        if escaped {
            escaped = false;
            return false;
        }
        escaped = character == '\\';
        matches!(character, '=' | ':' | ' ' | '\t' | '\x0c')
    });
    let (key, rest) = line.split_at(end.unwrap_or(line.len()));
    let blank = [' ', '\t', '\x0c'];
    let rest = rest.trim_start_matches(blank);
    let value = rest.strip_prefix(['=', ':']).unwrap_or(rest);
    (unescape(key), unescape(value.trim_start_matches(blank)))
}

fn unescape(text: &str) -> String {
    // As UTF-16, since Java writes a character outside the basic plane as two `\uXXXX`.
    let mut units = Vec::new();
    let mut characters = text.chars();
    while let Some(character) = characters.next() {
        let resolved = match character {
            '\\' => escape(&mut characters),
            other => Some(other as u32),
        };
        // ISO 8859-1 and `\uXXXX` both fit into one unit.
        units.extend(resolved.and_then(|code| u16::try_from(code).ok()));
    }
    String::from_utf16_lossy(&units)
}

/// The code of the escape sequence that follows a backslash.
fn escape(characters: &mut Chars<'_>) -> Option<u32> {
    let resolved = match characters.next()? {
        't' => '\t',
        'n' => '\n',
        'r' => '\r',
        'f' => '\x0c',
        'u' => {
            let digits: String = characters.by_ref().take(4).collect();
            return u32::from_str_radix(&digits, 16).ok();
        }
        other => other,
    };
    Some(u32::from(resolved))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_old_settings_are_imported_once_and_left_in_place() {
        let folder = tempfile::tempdir().unwrap();
        // As `Properties.store` writes them.
        let prefs = b"#Project Vault UI preferences\n#Mon Dec 28 10:00:00 CET 2026\n\
            hint.profiles.dismissed=true\nhint.accounts.dismissed=false\nlanguage=de\n\
            last.vault.path=/vaults/B\\u00FCro \\uD83D\\uDE00.pvault\ntheme.mode=DARK\n";
        fs::write(folder.path().join("prefs.properties"), prefs).unwrap();
        fs::write(
            folder.path().join("recent.txt"),
            "/vaults/Büro 😀.pvault\n\n/old.pvault",
        )
        .unwrap();
        let mut store = super::super::SettingsStore::load(folder.path().to_owned());
        let office = PathBuf::from("/vaults/Büro 😀.pvault");
        assert_eq!(
            store.get(),
            &StoredSettings {
                theme: Theme::Dark,
                language: Language::De,
                dismissed_hints: vec![Hint::Profiles],
                last_vault: Some(office.clone()),
                recent_vaults: vec![office, PathBuf::from("/old.pvault")],
            }
        );
        store
            .update(|settings| settings.theme = Theme::Light)
            .unwrap();
        let reloaded = super::super::SettingsStore::load(folder.path().to_owned());
        assert_eq!(reloaded.get().theme, Theme::Light, "not imported again");
        assert_eq!(
            fs::read(folder.path().join("prefs.properties")).unwrap(),
            prefs
        );
    }

    #[test]
    fn properties_are_read_as_java_does() {
        let parsed = parse_properties(
            b"  ! comment\r\nwindows=C\\:\\\\Users\\\\J\xF6rg\\\\a.pvault\nkey with=spaces\n\
              a\\ b : c\nlong=one \\\n    two\nempty\ntail=end\\",
        );
        let value = |key: &str| parsed.get(key).map(String::as_str);
        assert_eq!(value("windows"), Some("C:\\Users\\Jörg\\a.pvault"));
        assert_eq!(value("key"), Some("with=spaces"));
        assert_eq!(value("a b"), Some("c"));
        assert_eq!(value("long"), Some("one two"));
        assert_eq!(value("empty"), Some(""));
        assert_eq!(value("tail"), Some("end"));
        assert_eq!(parsed.len(), 6);
    }
}
