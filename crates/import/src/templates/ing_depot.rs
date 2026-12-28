use std::sync::LazyLock;

use regex::Regex;
use rust_decimal::Decimal;
use vault_protocol::Bank;

use super::{Parser, Template, captured, join_tokens, rightmost};
use crate::{
    DepotPosition, ImportError, ParsedDepotStatement, PdfDocument, PdfLine, PdfToken,
    StatementKind, currency_amount_to_cents, decimal, find_date, german_formats::pattern,
    is_currency_amount, text::is_blank,
};

/// The ING "Direkt-Depot" statement ("Depotauszug"), a holdings snapshot.
///
/// Columns: quantity at about x 67, security at 180, price at 414, market value at 506. A
/// position starts on a line with a quantity, the unit "Stück" or "Nominale" and its amounts; the
/// lines below add the rest of the name, the ISIN and the custody details. The last line states
/// the number of positions and the total.
pub(crate) const TEMPLATE: Template<ParsedDepotStatement> = Template {
    bank: Bank::Ing,
    kind: StatementKind::Depot,
    parser: Parser::Pdf { matches, parse },
};

static VALUATION_DATE: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"Depotauszug per ([0-9]{2}\.[0-9]{2}\.[0-9]{4})"));
static DEPOT_NUMBER: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"Direkt-Depot Nr\.:(?-u:\s)*([^\t\n\x0B\x0C\r ]+)"));
static POSITION_COUNT: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"Anzahl Posten:(?-u:\s)*([0-9]+)"));
static ISIN_AND_WKN: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"ISIN(?-u:\s)*\(WKN\):(?-u:\s)*([A-Z0-9]+)(?-u:\s)*\(([A-Z0-9]+)\)"));

const UNITS: [&str; 2] = ["Stück", "Nominale"];

fn matches(document: &PdfDocument) -> bool {
    let text = document.text();
    text.contains("ING-DiBa") && text.contains("Depotauszug")
}

fn parse(document: &PdfDocument) -> Result<ParsedDepotStatement, ImportError> {
    let text = document.text().replace('\n', " ");
    let holdings = read_holdings(document.lines())?;
    Ok(ParsedDepotStatement {
        template_id: "ing-depot",
        institution: "ING",
        depot_number: captured(&DEPOT_NUMBER, &text),
        valuation_date: captured(&VALUATION_DATE, &text).and_then(|date| find_date(&date)),
        currency: "EUR",
        positions: holdings
            .positions
            .into_iter()
            .map(DepotPosition::from)
            .collect(),
        total_value_cents: holdings.total_cents,
        stated_position_count: holdings.stated_count,
    })
}

#[derive(Default)]
struct Holdings {
    positions: Vec<Position>,
    total_cents: Option<i64>,
    stated_count: Option<usize>,
}

struct Position {
    quantity: Decimal,
    market_value_cents: i64,
    price_text: Option<String>,
    name_parts: Vec<String>,
    isin: Option<String>,
    wkn: Option<String>,
}

fn read_holdings(lines: &[PdfLine]) -> Result<Holdings, ImportError> {
    let mut holdings = Holdings::default();
    let table = lines
        .iter()
        .skip_while(|line| !line.text.contains("Stücke/Nominale"))
        .skip(1);
    for line in table {
        if line.text.contains("Gesamtkurswert") || line.text.contains("Anzahl Posten") {
            holdings.total_cents = rightmost(amounts(line))
                .map(|total| currency_amount_to_cents(&total.text))
                .transpose()?;
            holdings.stated_count =
                captured(&POSITION_COUNT, &line.text).and_then(|count| count.parse().ok());
            break;
        }
        if let Some(position) = position_start(line)? {
            holdings.positions.push(position);
        } else if let Some(position) = holdings.positions.last_mut() {
            position.add_details(line);
        }
    }
    Ok(holdings)
}

fn amounts(line: &PdfLine) -> impl Iterator<Item = &PdfToken> {
    line.tokens
        .iter()
        .filter(|token| is_currency_amount(&token.text))
}

/// The position that starts on this line, if any.
fn position_start(line: &PdfLine) -> Result<Option<Position>, ImportError> {
    let quantity = line
        .tokens
        .first()
        .filter(|token| token.x < 150.0)
        .and_then(|token| decimal(&token.text).ok());
    let (Some(quantity), Some(market_value)) = (quantity, rightmost(amounts(line))) else {
        return Ok(None);
    };
    if !UNITS.iter().any(|unit| line.text.contains(unit)) {
        return Ok(None);
    }
    let price = rightmost(amounts(line).filter(|token| !std::ptr::eq(*token, market_value)));
    Ok(Some(Position {
        quantity,
        market_value_cents: currency_amount_to_cents(&market_value.text)?,
        price_text: price.map(|token| token.text.clone()),
        name_parts: vec![name_part(line)],
        isin: None,
        wkn: None,
    }))
}

fn name_part(line: &PdfLine) -> String {
    join_tokens(line.tokens.iter().filter(|token| {
        (165.0..=360.0).contains(&token.x) && !UNITS.contains(&token.text.as_str())
    }))
}

impl Position {
    fn add_details(&mut self, line: &PdfLine) {
        if let Some(captures) = ISIN_AND_WKN.captures(&line.text) {
            self.isin = Some(captures[1].to_owned());
            self.wkn = Some(captures[2].to_owned());
        } else if !line.text.starts_with("Verwahrart") && !line.text.starts_with("Lagerland") {
            self.name_parts.push(name_part(line));
        }
    }
}

impl From<Position> for DepotPosition {
    fn from(position: Position) -> Self {
        let parts: Vec<String> = position
            .name_parts
            .into_iter()
            .filter(|part| !is_blank(part))
            .collect();
        Self {
            name: parts.join(" "),
            isin: position.isin,
            wkn: position.wkn,
            quantity: position.quantity,
            price_text: position.price_text,
            market_value_cents: position.market_value_cents,
            currency: "EUR".to_owned(),
        }
    }
}
