use vault_protocol::Bank;

use super::{Parser, Template};
use crate::{
    CsvDocument, ImportError, ParsedStatement, ParsedTransaction, StatementKind, amount_to_cents,
    csv::{cell, raw_cell},
    find_date,
    text::{join_non_blank, non_blank},
};

/// The DKB "Umsatzliste" of a current or savings account.
///
/// A header block (`"Girokonto";"DE…"`, a `Kontostand vom …` line) precedes the table. Only
/// booked rows are imported: pending ones are provisional and would break the de-duplication
/// once they book. Booking date and amount equal those of the PDF statement, so an export and
/// the later PDF de-duplicate against each other.
pub(crate) const TEMPLATE: Template<ParsedStatement> = Template {
    bank: Bank::Dkb,
    kind: StatementKind::Giro,
    parser: Parser::Csv { matches, parse },
};

const ACCOUNT_TYPES: [&str; 4] = ["Girokonto", "Tagesgeld", "Festgeld", "Geldmarktkonto"];
const FIRST_COLUMN: &str = "Buchungsdatum";

fn matches(document: &CsvDocument) -> bool {
    ACCOUNT_TYPES.contains(&document.cell(0, 0))
        && document.table(FIRST_COLUMN).is_some_and(|(header, _)| {
            has_column(header, "Betrag (€)") && has_column(header, "Zahlungsempfänger*in")
        })
}

pub(super) fn has_column(header: &[String], title: &str) -> bool {
    header.iter().any(|cell| crate::text::trim(cell) == title)
}

fn parse(document: &CsvDocument) -> Result<ParsedStatement, ImportError> {
    let balance_row = document.row_starting(|first| first.starts_with("Kontostand vom"));
    let (_, rows) = document
        .table(FIRST_COLUMN)
        .ok_or(ImportError::Unsupported)?;
    let transactions = rows
        .iter()
        .filter_map(|row| parse_row(row).transpose())
        .collect::<Result<_, _>>()?;
    Ok(ParsedStatement {
        template_id: "dkb-csv-giro",
        kind: StatementKind::Giro,
        institution: "DKB",
        account_ref: non_blank(document.cell(0, 0)),
        iban: non_blank(&document.cell(0, 1).replace(' ', "")),
        statement_number: None,
        period_start: None,
        period_end: balance_row.and_then(|row| find_date(raw_cell(row, 0))),
        currency: "EUR",
        opening_balance_cents: None, // an export has only the current balance
        closing_balance_cents: balance_row.and_then(|row| balance_to_cents(raw_cell(row, 1))),
        transactions,
    })
}

/// A balance such as `24.422,30 €` or `-179,37 EUR`.
pub(super) fn balance_to_cents(text: &str) -> Option<i64> {
    amount_to_cents(&text.replace('€', "").replace("EUR", "")).ok()
}

/// The transaction of a row, `None` if it has no date or is not booked yet.
fn parse_row(row: &[String]) -> Result<Option<ParsedTransaction>, ImportError> {
    let Some(booking_date) = booked_date(row) else {
        return Ok(None);
    };
    let (payer, recipient, purpose) = (cell(row, 3), cell(row, 4), cell(row, 5));
    let direction = cell(row, 6);
    // The counterparty is the other side: the payer of a credit, the recipient of a debit.
    let (first, second) = if direction.eq_ignore_ascii_case("Eingang") {
        (payer, recipient)
    } else {
        (recipient, payer)
    };
    let counterparty = if first.is_empty() { second } else { first };
    Ok(Some(ParsedTransaction {
        booking_date,
        value_date: find_date(raw_cell(row, 1)),
        amount_cents: amount_to_cents(raw_cell(row, 8))?,
        counterparty: non_blank(counterparty),
        purpose: purpose.to_owned(),
        raw_text: join_non_blank([counterparty, purpose], " | "),
        booking_type: non_blank(direction),
    }))
}

/// The date in the first column if the row's status is "booked".
pub(super) fn booked_date(row: &[String]) -> Option<jiff::civil::Date> {
    find_date(raw_cell(row, 0)).filter(|_| raw_cell(row, 2).eq_ignore_ascii_case("Gebucht"))
}
