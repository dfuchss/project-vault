use std::path::Path;

use vault_protocol::Bank;

use crate::{
    CsvDocument, DepotImport, ImportError, PdfDocument, StatementImport, StatementKind,
    templates::{DEPOTS, STATEMENTS, Template},
};

/// A statement file, read but not interpreted yet.
#[derive(Debug, Clone, PartialEq)]
pub enum SourceDocument {
    Pdf(PdfDocument),
    Csv(CsvDocument),
}

impl SourceDocument {
    /// Reads a `.csv` file as CSV and any other file as PDF.
    pub fn read(path: &Path) -> Result<Self, ImportError> {
        let bytes = std::fs::read(path)?;
        let is_csv = path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("csv"));
        Ok(if is_csv {
            Self::Csv(CsvDocument::from_bytes(&bytes))
        } else {
            Self::Pdf(PdfDocument::from_bytes(&bytes)?)
        })
    }
}

/// Parses an account statement and checks its balance. `accepted` and `banks` are what the
/// target account can hold; anything else is rejected rather than filed into the wrong account.
pub fn import_statement(
    document: &SourceDocument,
    accepted: &[StatementKind],
    banks: &[Bank],
) -> Result<StatementImport, ImportError> {
    parse(STATEMENTS, document, accepted, banks).map(StatementImport::from)
}

/// Parses a securities statement and checks its total. Separate from [`import_statement`]
/// because a Depot is a snapshot of positions, not a list of transactions.
pub fn import_depot(document: &SourceDocument, banks: &[Bank]) -> Result<DepotImport, ImportError> {
    parse(DEPOTS, document, &[StatementKind::Depot], banks).map(DepotImport::from)
}

fn parse<S>(
    templates: &[Template<S>],
    document: &SourceDocument,
    accepted: &[StatementKind],
    banks: &[Bank],
) -> Result<S, ImportError> {
    let template = templates
        .iter()
        .find(|template| template.matches(document))
        .ok_or(ImportError::Unsupported)?;
    if !banks.contains(&template.bank) {
        return Err(ImportError::WrongBank {
            found: template.bank,
            expected: banks.to_vec(),
        });
    }
    if !accepted.contains(&template.kind) {
        return Err(ImportError::WrongKind {
            found: template.kind,
            accepted: accepted.to_vec(),
        });
    }
    template.parse(document)
}
