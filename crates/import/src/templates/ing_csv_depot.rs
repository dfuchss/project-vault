use std::sync::LazyLock;

use regex::Regex;
use vault_protocol::Bank;

use super::{Parser, Template, dkb_csv_giro::has_column};
use crate::{
    CsvDocument, DepotPosition, ImportError, ParsedDepotStatement, StatementKind, amount_to_cents,
    csv::{cell, raw_cell},
    decimal, find_date,
    german_formats::pattern,
    text::{join_non_blank, non_blank, trim},
};

/// The ING "Depotübersicht", a holdings snapshot. Its last row ("Depot-Gesamtwert") has the total
/// in the market value column.
pub(crate) const TEMPLATE: Template<ParsedDepotStatement> = Template {
    bank: Bank::Ing,
    kind: StatementKind::Depot,
    parser: Parser::Csv { matches, parse },
};

static ISIN: LazyLock<Regex> = LazyLock::new(|| pattern("^[A-Z]{2}[A-Z0-9]{9}[0-9]$"));

/// Column indices of the table.
mod column {
    pub(super) const ISIN: usize = 0;
    pub(super) const NAME: usize = 1;
    pub(super) const QUANTITY: usize = 2;
    pub(super) const TOTAL_LABEL: usize = 5;
    pub(super) const PRICE: usize = 8;
    pub(super) const PRICE_CURRENCY: usize = 9;
    pub(super) const MARKET_VALUE: usize = 12;
    pub(super) const MARKET_VALUE_CURRENCY: usize = 13;
}

fn matches(document: &CsvDocument) -> bool {
    let is_depot = document
        .cell(0, 0)
        .get(..5)
        .is_some_and(|start| start.eq_ignore_ascii_case("Depot"));
    is_depot
        && document
            .table("ISIN")
            .is_some_and(|(header, _)| has_column(header, "Kurswert"))
}

fn parse(document: &CsvDocument) -> Result<ParsedDepotStatement, ImportError> {
    let (_, rows) = document.table("ISIN").ok_or(ImportError::Unsupported)?;
    let total_value_cents = rows
        .iter()
        .find(|row| raw_cell(row, column::TOTAL_LABEL).contains("Gesamtwert"))
        .and_then(|row| row.get(column::MARKET_VALUE))
        .map(|total| amount_to_cents(total))
        .transpose()?;
    let positions = rows
        .iter()
        .filter(|row| ISIN.is_match(cell(row, column::ISIN)))
        .map(|row| parse_position(row))
        .collect::<Result<_, _>>()?;
    Ok(ParsedDepotStatement {
        template_id: "ing-csv-depot",
        institution: "ING",
        depot_number: document
            .row_starting(|first| first == "Depotnummer")
            .and_then(|row| non_blank(raw_cell(row, 1))),
        valuation_date: find_date(document.cell(0, 0)),
        currency: "EUR",
        positions,
        total_value_cents,
        stated_position_count: None, // the export states none
    })
}

fn parse_position(row: &[String]) -> Result<DepotPosition, ImportError> {
    let price = join_non_blank(
        [cell(row, column::PRICE), cell(row, column::PRICE_CURRENCY)],
        " ",
    );
    Ok(DepotPosition {
        name: cell(row, column::NAME).to_owned(),
        isin: Some(trim(&row[column::ISIN]).to_owned()),
        wkn: None,
        quantity: decimal(raw_cell(row, column::QUANTITY))?,
        price_text: non_blank(&price),
        market_value_cents: amount_to_cents(raw_cell(row, column::MARKET_VALUE))?,
        currency: non_blank(raw_cell(row, column::MARKET_VALUE_CURRENCY))
            .unwrap_or_else(|| "EUR".to_owned()),
    })
}
