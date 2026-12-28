use vault_protocol::Bank;

use super::{
    Parser, Template,
    dkb_csv_giro::{balance_to_cents, booked_date, has_column},
};
use crate::{
    CsvDocument, ImportError, ParsedStatement, ParsedTransaction, StatementKind, amount_to_cents,
    csv::{cell, raw_cell},
    find_date,
    text::non_blank,
};

/// The DKB "Umsatzliste" of a Visa card.
///
/// The dates map to those of the PDF statement, so that both de-duplicate: its booking date is
/// the settlement (`Wertstellung`), its value date the purchase (`Belegdatum`).
pub(crate) const TEMPLATE: Template<ParsedStatement> = Template {
    bank: Bank::Dkb,
    kind: StatementKind::CreditCard,
    parser: Parser::Csv { matches, parse },
};

const FIRST_COLUMN: &str = "Belegdatum";

fn matches(document: &CsvDocument) -> bool {
    ["Karte", "Kreditkarte"].contains(&document.cell(0, 0))
        && document.table(FIRST_COLUMN).is_some_and(|(header, _)| {
            has_column(header, "Beschreibung") && has_column(header, "Betrag (€)")
        })
}

fn parse(document: &CsvDocument) -> Result<ParsedStatement, ImportError> {
    let balance_row = document.row_starting(|first| first.starts_with("Saldo vom"));
    let (_, rows) = document
        .table(FIRST_COLUMN)
        .ok_or(ImportError::Unsupported)?;
    let transactions = rows
        .iter()
        .filter_map(|row| parse_row(row).transpose())
        .collect::<Result<_, _>>()?;
    Ok(ParsedStatement {
        template_id: "dkb-csv-visa",
        kind: StatementKind::CreditCard,
        institution: "DKB",
        account_ref: non_blank(document.cell(0, 2)).or_else(|| non_blank(document.cell(0, 1))),
        iban: None,
        statement_number: None,
        period_start: None,
        period_end: balance_row.and_then(|row| find_date(raw_cell(row, 0))),
        currency: "EUR",
        opening_balance_cents: None,
        closing_balance_cents: balance_row.and_then(|row| balance_to_cents(raw_cell(row, 1))),
        transactions,
    })
}

/// The transaction of a row, `None` if it has no date or is not booked yet.
fn parse_row(row: &[String]) -> Result<Option<ParsedTransaction>, ImportError> {
    let Some(purchase_date) = booked_date(row) else {
        return Ok(None);
    };
    let description = cell(row, 3);
    Ok(Some(ParsedTransaction {
        booking_date: find_date(raw_cell(row, 1)).unwrap_or(purchase_date),
        value_date: Some(purchase_date),
        amount_cents: amount_to_cents(raw_cell(row, 5))?,
        counterparty: non_blank(description),
        purpose: description.to_owned(),
        raw_text: description.to_owned(),
        booking_type: non_blank(cell(row, 4)),
    }))
}
