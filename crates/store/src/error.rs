/// Why a vault operation failed. Carries no row contents, so an error may be logged.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("a file already exists at this path")]
    AlreadyExists,
    #[error("no vault found at this path")]
    NotFound,
    #[error("the file is not a vault")]
    NotAVault,
    /// Written by a newer app version, or by hand.
    #[error("unknown name in column {column}")]
    UnknownName { column: &'static str },
    #[error("date out of range in column {column}")]
    InvalidDate { column: &'static str },
    #[error("cannot access the vault file: {0}")]
    File(#[from] std::io::Error),
    #[error("database error: {0}")]
    Database(rusqlite::Error),
}

impl From<rusqlite::Error> for StoreError {
    fn from(error: rusqlite::Error) -> Self {
        match error.sqlite_error_code() {
            Some(rusqlite::ErrorCode::NotADatabase) => Self::NotAVault,
            _ => Self::Database(error),
        }
    }
}
