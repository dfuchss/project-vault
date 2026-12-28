//! One parser per bank, document type and file format.

mod dkb_csv_giro;
mod dkb_csv_visa;
mod dkb_giro;
mod dkb_visa;
mod ing_csv_depot;
mod ing_depot;

use regex::Regex;
use vault_protocol::Bank;

use crate::{
    CsvDocument, ImportError, ParsedDepotStatement, ParsedStatement, PdfDocument, PdfToken,
    StatementKind, importer::SourceDocument,
};

/// How a template recognises and parses its documents; `S` is the kind of statement it yields.
pub(crate) enum Parser<S> {
    Pdf {
        matches: fn(&PdfDocument) -> bool,
        parse: fn(&PdfDocument) -> Result<S, ImportError>,
    },
    Csv {
        matches: fn(&CsvDocument) -> bool,
        parse: fn(&CsvDocument) -> Result<S, ImportError>,
    },
}

/// The bank and the kind route an import to an account that can hold it.
pub(crate) struct Template<S> {
    pub(crate) bank: Bank,
    pub(crate) kind: StatementKind,
    pub(crate) parser: Parser<S>,
}

impl<S> Template<S> {
    pub(crate) fn matches(&self, document: &SourceDocument) -> bool {
        match (&self.parser, document) {
            (Parser::Pdf { matches, .. }, SourceDocument::Pdf(pdf)) => matches(pdf),
            (Parser::Csv { matches, .. }, SourceDocument::Csv(csv)) => matches(csv),
            _ => false,
        }
    }

    pub(crate) fn parse(&self, document: &SourceDocument) -> Result<S, ImportError> {
        match (&self.parser, document) {
            (Parser::Pdf { parse, .. }, SourceDocument::Pdf(pdf)) => parse(pdf),
            (Parser::Csv { parse, .. }, SourceDocument::Csv(csv)) => parse(csv),
            _ => Err(ImportError::Unsupported),
        }
    }
}

/// The account statement templates; the first match wins.
pub(crate) const STATEMENTS: &[Template<ParsedStatement>] = &[
    dkb_giro::TEMPLATE,
    dkb_visa::TEMPLATE,
    dkb_csv_giro::TEMPLATE,
    dkb_csv_visa::TEMPLATE,
];

pub(crate) const DEPOTS: &[Template<ParsedDepotStatement>] =
    &[ing_depot::TEMPLATE, ing_csv_depot::TEMPLATE];

/// The token furthest to the right, the first one if several start at the same x.
fn rightmost<'a>(tokens: impl IntoIterator<Item = &'a PdfToken>) -> Option<&'a PdfToken> {
    tokens
        .into_iter()
        .reduce(|best, token| if token.x > best.x { token } else { best })
}

/// The texts of the tokens, joined with spaces and trimmed.
fn join_tokens<'a>(tokens: impl IntoIterator<Item = &'a PdfToken>) -> String {
    let texts: Vec<&str> = tokens
        .into_iter()
        .map(|token| token.text.as_str())
        .collect();
    crate::text::trim(&texts.join(" ")).to_owned()
}

/// The first capture group of the first match.
fn captured(pattern: &Regex, text: &str) -> Option<String> {
    Some(pattern.captures(text)?.get(1)?.as_str().to_owned())
}
