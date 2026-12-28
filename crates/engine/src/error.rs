use vault_protocol::CommandError;
use vault_store::StoreError;

/// What every command returns.
pub type EngineResult<T> = Result<T, CommandError>;

/// The result of a step inside a command.
pub(crate) type StepResult<T> = Result<T, StepError>;

/// Why a step failed. Unlike a [`CommandError`] it can be made from a [`StoreError`], which
/// `Vault::in_transaction` needs.
#[derive(Debug)]
pub(crate) enum StepError {
    Store(StoreError),
    Refused(CommandError),
}

impl From<StoreError> for StepError {
    fn from(error: StoreError) -> Self {
        Self::Store(error)
    }
}

impl From<CommandError> for StepError {
    fn from(error: CommandError) -> Self {
        Self::Refused(error)
    }
}

impl From<StepError> for CommandError {
    fn from(error: StepError) -> Self {
        match error {
            StepError::Store(error) => Self::VaultUnusable {
                detail: error.to_string(),
            },
            StepError::Refused(error) => error,
        }
    }
}

/// The error of opening or creating the vault file called `name`.
pub(crate) fn of_file(error: &StoreError, name: String) -> CommandError {
    match error {
        StoreError::NotFound => CommandError::VaultNotFound { name },
        StoreError::NotAVault => CommandError::NotAVault { name },
        other => CommandError::VaultUnusable {
            detail: other.to_string(),
        },
    }
}
