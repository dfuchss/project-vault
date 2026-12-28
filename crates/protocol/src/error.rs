use serde::{Deserialize, Serialize};

use crate::{AccountType, Bank};

/// Why a command failed. The UI words it in the user's language, so it carries a code with
/// parameters and no text: `{"code": "vaultNotFound", "params": {"name": "…"}}`. A `detail` is
/// the technical reason, in English.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "code", content = "params", rename_all = "camelCase")]
pub enum CommandError {
    /// The vault file `name` does not exist.
    VaultNotFound {
        name: String,
    },
    /// The file `name` is no vault.
    NotAVault {
        name: String,
    },
    /// The vault cannot be read or written.
    VaultUnusable {
        detail: String,
    },
    /// The command needs an open vault.
    NoVaultOpen,
    SettingsNotSaved {
        detail: String,
    },
    /// The item is gone, so the view is out of date.
    Missing {
        item: Item,
    },
    /// The dialog should not have offered to save this.
    InvalidInput {
        field: InputField,
    },
    /// The category is disabled, or the sign of an amount rules it out.
    CategoryNotAllowed,
    /// A built-in category cannot be edited or deleted, and only some can be disabled.
    CategoryProtected,
    /// No statement of the bank fits such an account.
    AccountNotSupported {
        bank: Bank,
        account_type: AccountType,
    },
    /// There is no reviewed import to commit.
    NoPendingImport,
    /// The export cannot be written.
    FileNotWritten {
        detail: String,
    },
    /// The web browser did not open a page.
    BrowserNotOpened {
        detail: String,
    },
}

/// Something a command refers to by its id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Item {
    Account,
    Category,
    ImportBatch,
    Profile,
    RecurringSeries,
    Rule,
    Transaction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum InputField {
    /// Must not be blank.
    Name,
    /// Must have at least [`MIN_KEYWORD_LENGTH`](crate::MIN_KEYWORD_LENGTH) characters.
    Keyword,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn an_error_is_a_code_with_parameters() {
        for (error, expected) in [
            (
                CommandError::Missing {
                    item: Item::ImportBatch,
                },
                json!({ "code": "missing", "params": { "item": "importBatch" } }),
            ),
            (CommandError::NoVaultOpen, json!({ "code": "noVaultOpen" })),
        ] {
            assert_eq!(serde_json::to_value(&error).unwrap(), expected);
            assert_eq!(
                serde_json::from_value::<CommandError>(expected).unwrap(),
                error
            );
        }
    }
}
