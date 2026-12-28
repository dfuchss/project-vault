use vault_protocol::Bank;

use crate::StatementKind;

/// Why a file could not be imported. Carries no file name and no statement content, so an error
/// may be logged; the caller knows which file it passed.
#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    #[error("cannot read the file: {0}")]
    Read(#[from] std::io::Error),
    #[error("cannot read the PDF: {0}")]
    Pdf(#[from] lopdf::Error),
    #[error("the PDF is protected by a password")]
    PasswordProtected,
    #[error("no statement template matches")]
    Unsupported,
    /// The bank decides how a file is parsed, so accounts are bound to one.
    #[error("statement of another bank: {}", found.name())]
    WrongBank { found: Bank, expected: Vec<Bank> },
    /// For example a card statement for a current account.
    #[error("statement of another kind: {found:?}")]
    WrongKind {
        found: StatementKind,
        accepted: Vec<StatementKind>,
    },
    #[error("the Soll/Haben header row is missing")]
    MissingHeader,
    #[error("invalid amount")]
    InvalidAmount,
    #[error("invalid date")]
    InvalidDate,
}
