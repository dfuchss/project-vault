//! The errors of the commands, which the UI words in the user's language
//! (`app/ui/src/i18n/errors.rs`).

use vault_protocol::CommandError;
use vault_store::StoreError;

pub(crate) type CommandResult<T> = Result<T, CommandError>;

/// The error of an operation on the vault file called `name`.
pub(crate) fn vault_error(error: &StoreError, name: String) -> CommandError {
    match error {
        StoreError::NotFound => CommandError::VaultNotFound { name },
        StoreError::NotAVault => CommandError::NotAVault { name },
        other => CommandError::VaultUnusable {
            detail: other.to_string(),
        },
    }
}
