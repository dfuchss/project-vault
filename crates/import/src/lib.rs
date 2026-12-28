//! Bank statement import: PDF and CSV files in, checked and typed statements out.

mod bank_catalog;
mod csv;
mod dedup;
mod depot;
mod error;
mod german_formats;
mod importer;
mod pdf;
mod statement;
mod templates;
mod text;

pub use bank_catalog::{is_supported, supported_banks, supported_kinds};
pub use csv::CsvDocument;
pub use dedup::{DedupKeys, coarse_key, content_hash, duplicate_flags};
pub use depot::{DepotCheck, DepotImport, DepotPosition, ParsedDepotStatement};
pub use error::ImportError;
pub use german_formats::{
    amount_to_cents, currency_amount_to_cents, decimal, find_date, is_amount, is_currency_amount,
};
pub use importer::{SourceDocument, import_depot, import_statement};
pub use pdf::{PdfDocument, PdfLine, PdfToken};
pub use statement::{
    BalanceCheck, ParsedStatement, ParsedTransaction, StatementImport, StatementKind,
};
