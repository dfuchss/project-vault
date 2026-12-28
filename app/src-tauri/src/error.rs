//! The errors of the commands, which the UI words in the user's language
//! (`app/ui/src/i18n/errors.rs`).

use vault_protocol::CommandError;

pub(crate) type CommandResult<T> = Result<T, CommandError>;
