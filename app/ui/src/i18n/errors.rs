//! What a failed command tells the user.

use super::{Language, common, text};
use crate::api::CallError;
use vault_protocol::CommandError;

text!(
    not_a_vault(name: &str),
    "{name} is not a vault.",
    "{name} ist kein Vault."
);
text!(
    vault_unusable(detail: &str),
    "The vault cannot be used: {detail}",
    "Der Vault kann nicht verwendet werden: {detail}"
);
text!(
    settings_not_saved(detail: &str),
    "The settings could not be saved: {detail}",
    "Die Einstellungen konnten nicht gespeichert werden: {detail}"
);
text!(
    file_not_written(detail: &str),
    "The file could not be written: {detail}",
    "Die Datei konnte nicht geschrieben werden: {detail}"
);
text!(
    browser_not_opened(detail: &str),
    "The browser could not be opened: {detail}",
    "Der Browser konnte nicht geöffnet werden: {detail}"
);
text!(
    unexpected(detail: &str),
    "Something went wrong: {detail}",
    "Etwas ist schiefgelaufen: {detail}"
);

pub(crate) fn call_error(language: Language, error: &CallError) -> String {
    match error {
        CallError::Command(error) => command_error(language, error),
        CallError::Unexpected(detail) => unexpected(language, detail),
    }
}

fn command_error(language: Language, error: &CommandError) -> String {
    let plain = match error {
        CommandError::VaultNotFound { name } => return common::vault_not_found(language, name),
        CommandError::NotAVault { name } => return not_a_vault(language, name),
        CommandError::VaultUnusable { detail } => return vault_unusable(language, detail),
        CommandError::SettingsNotSaved { detail } => return settings_not_saved(language, detail),
        CommandError::FileNotWritten { detail } => return file_not_written(language, detail),
        CommandError::BrowserNotOpened { detail } => return browser_not_opened(language, detail),
        CommandError::NoVaultOpen => language.pick("No vault is open.", "Kein Vault ist geöffnet."),
        CommandError::Missing { .. } => language.pick(
            "This no longer exists. Reload the view.",
            "Das gibt es nicht mehr. Lade die Ansicht neu.",
        ),
        CommandError::InvalidInput { .. } => language.pick(
            "Something in the form is missing or too short.",
            "Im Formular fehlt etwas oder ist zu kurz.",
        ),
        CommandError::CategoryNotAllowed => language.pick(
            "This category does not fit the transaction.",
            "Diese Kategorie passt nicht zum Umsatz.",
        ),
        CommandError::CategoryProtected => language.pick(
            "This built-in category cannot be changed.",
            "Diese vorgegebene Kategorie kann nicht geändert werden.",
        ),
        CommandError::AccountNotSupported { .. } => language.pick(
            "The bank offers no statements for this account type.",
            "Für diese Kontoart gibt es keine Auszüge dieser Bank.",
        ),
        CommandError::NoPendingImport => language.pick(
            "There is no reviewed import to save.",
            "Es gibt keinen geprüften Import zum Speichern.",
        ),
    };
    plain.to_owned()
}
