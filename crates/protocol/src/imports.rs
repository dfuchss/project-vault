//! Importing statements: the review before anything is stored, and what came of it.

use serde::{Deserialize, Serialize};

use crate::{Bank, CalendarDate, StatementKind};

/// The parsed files of one import, to be reviewed before they are stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportReview {
    /// Names this review when it is committed.
    pub id: u64,
    pub files: Vec<FilePreview>,
    /// The files that cannot be imported. They are left out.
    pub failures: Vec<FileFailure>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FilePreview {
    pub source_name: String,
    pub check: StatementCheck,
    pub warnings: Vec<ImportWarning>,
    pub content: PreviewContent,
}

/// The outcome of the integrity check of a statement: do the entries add up to its totals?
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StatementCheck {
    Passed,
    Failed,
    /// The file does not state the totals, as in a CSV export.
    NotVerifiable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PreviewContent {
    Transactions {
        rows: Vec<PreviewTransaction>,
        /// How many of the rows are stored already and will be skipped.
        duplicates: usize,
    },
    Depot {
        valuation_date: Option<CalendarDate>,
        positions: Vec<PreviewPosition>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreviewTransaction {
    pub booking_date: CalendarDate,
    pub counterparty: Option<String>,
    pub purpose: String,
    pub amount_cents: i64,
    pub is_duplicate: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreviewPosition {
    pub name: String,
    pub market_value_cents: i64,
}

/// Something to look at before importing a file. It does not prevent the import.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ImportWarning {
    IbanMismatch {
        account: String,
        statement: String,
    },
    BankMismatch {
        account: String,
        statement: String,
    },
    /// Every transaction of the file is stored already.
    NothingNew {
        transactions: usize,
    },
    /// The Depot has a snapshot of this day, which will be replaced.
    ReplacesSnapshot {
        date: CalendarDate,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileFailure {
    pub source_name: String,
    pub reason: ImportFailure,
}

/// Why a file cannot be imported. A `detail` is the technical reason, in English.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ImportFailure {
    Unreadable {
        detail: String,
    },
    PasswordProtected,
    /// No statement that this app knows.
    Unsupported,
    WrongBank {
        found: Bank,
        expected: Vec<Bank>,
    },
    /// For example a card statement for a current account.
    WrongKind {
        found: StatementKind,
        accepted: Vec<StatementKind>,
    },
    /// A known statement with content that cannot be read.
    Malformed {
        detail: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportOutcome {
    /// How many transactions or positions were stored.
    pub stored: usize,
    pub classification: ClassificationOutcome,
}

/// What an automatic categorization did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClassificationOutcome {
    /// Transactions that got a category from a rule.
    pub committed: usize,
    /// Transactions that got a suggestion.
    pub suggested: usize,
    /// The embedding model failed, so only the statistical model made suggestions.
    pub embedding_failed: bool,
}

/// How far a long command is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Progress {
    pub stage: ProgressStage,
    pub done: usize,
    pub total: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProgressStage {
    /// Counts files.
    ReadingFiles,
    /// Counts the texts the embedding model has read.
    Suggesting,
}
