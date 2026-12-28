use std::sync::LazyLock;

use jiff::civil::Date;
use regex::Regex;
use vault_protocol::Bank;

use super::{Parser, Template, captured, join_tokens, rightmost};
use crate::{
    ImportError, ParsedStatement, ParsedTransaction, PdfDocument, PdfLine, PdfToken, StatementKind,
    amount_to_cents, find_date,
    german_formats::pattern,
    is_amount,
    text::{join_non_blank, non_blank, trim},
};

/// The DKB Visa card statement ("Kreditkartenabrechnung").
///
/// Columns: purchase date at about x 43, booking date at 82, merchant at 125, an optional foreign
/// currency block from 300 on, the EUR amount at 535 to 555 and, as a token of its own, the sign
/// at 573. The EUR amount is the last amount before the sign, which skips the foreign amount and
/// the exchange rate. "Saldo letzte Abrechnung" is the opening, "Neuer Saldo" the closing balance.
pub(crate) const TEMPLATE: Template<ParsedStatement> = Template {
    bank: Bank::Dkb,
    kind: StatementKind::CreditCard,
    parser: Parser::Pdf { matches, parse },
};

static PERIOD: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"Abrechnung vom ([0-9]{2}\.[0-9]{2}\.[0-9]{4}) bis ([0-9]{2}\.[0-9]{2}\.[0-9]{4})")
});
static CARD: LazyLock<Regex> = LazyLock::new(|| pattern(r"DKB-VISA-Card:(?-u:\s)*([0-9X ]{6,})"));

fn matches(document: &PdfDocument) -> bool {
    let text = document.text();
    text.contains("DKB-VISA-Card")
        || (text.contains("Abrechnung vom") && text.contains("Neuer Saldo"))
}

fn parse(document: &PdfDocument) -> Result<ParsedStatement, ImportError> {
    let period = PERIOD.captures(document.text());
    let period_date = |group: usize| find_date(period.as_ref()?.get(group)?.as_str());
    let bookings = read_bookings(document.lines())?;
    Ok(ParsedStatement {
        template_id: "dkb-visa",
        kind: StatementKind::CreditCard,
        institution: "DKB",
        account_ref: captured(&CARD, document.text()).map(|card| trim(&card).to_owned()),
        iban: None,
        statement_number: None,
        period_start: period_date(1),
        period_end: period_date(2),
        currency: "EUR",
        opening_balance_cents: bookings.opening_cents,
        closing_balance_cents: bookings.closing_cents,
        transactions: bookings
            .entries
            .into_iter()
            .map(ParsedTransaction::from)
            .collect(),
    })
}

#[derive(Default)]
struct Bookings {
    opening_cents: Option<i64>,
    closing_cents: Option<i64>,
    entries: Vec<Entry>,
}

struct Entry {
    booking_date: Date,
    value_date: Date,
    amount_cents: i64,
    /// The merchant and its continuation lines.
    merchant: Vec<String>,
}

fn read_bookings(lines: &[PdfLine]) -> Result<Bookings, ImportError> {
    let mut bookings = Bookings::default();
    for line in lines {
        if bookings.opening_cents.is_none() && line.text.contains("Saldo letzte Abrechnung") {
            bookings.opening_cents = signed_amount(line)?;
        } else if line.text.contains("Neuer Saldo") {
            bookings.closing_cents = signed_amount(line)?;
            break; // only legal text follows
        } else if let Some(value_date) = date_in(line, 35.0, 72.0) {
            if let Some(amount_cents) = signed_amount(line)? {
                bookings.entries.push(Entry {
                    booking_date: date_in(line, 72.0, 120.0).unwrap_or(value_date),
                    value_date,
                    amount_cents,
                    merchant: vec![merchant(line)],
                });
            }
        } else if let Some(entry) = bookings.entries.last_mut()
            && sign(line).is_none()
        {
            entry.merchant.push(merchant(line));
        }
    }
    Ok(bookings)
}

/// The date of the first token in the column (both bounds inclusive) that has one.
fn date_in(line: &PdfLine, from_x: f32, to_x: f32) -> Option<Date> {
    line.tokens
        .iter()
        .filter(|token| (from_x..=to_x).contains(&token.x))
        .find_map(|token| find_date(&token.text))
}

fn sign(line: &PdfLine) -> Option<&PdfToken> {
    line.tokens
        .iter()
        .rfind(|token| matches!(token.text.as_str(), "-" | "+") && token.x > 500.0)
}

/// The EUR amount of the line: `-` is a charge, `+` a credit.
fn signed_amount(line: &PdfLine) -> Result<Option<i64>, ImportError> {
    let Some(sign) = sign(line) else {
        return Ok(None);
    };
    let candidates = line
        .tokens
        .iter()
        .filter(|token| token.x < sign.x && is_amount(&token.text));
    let Some(amount) = rightmost(candidates) else {
        return Ok(None);
    };
    let magnitude = amount_to_cents(&amount.text)?.abs();
    Ok(Some(if sign.text == "-" {
        -magnitude
    } else {
        magnitude
    }))
}

fn merchant(line: &PdfLine) -> String {
    join_tokens(
        line.tokens
            .iter()
            .filter(|token| (118.0..=290.0).contains(&token.x)),
    )
}

impl From<Entry> for ParsedTransaction {
    fn from(entry: Entry) -> Self {
        let merchant = join_non_blank(entry.merchant.iter().map(String::as_str), " ");
        Self {
            booking_date: entry.booking_date,
            value_date: Some(entry.value_date),
            amount_cents: entry.amount_cents,
            counterparty: non_blank(&merchant),
            purpose: merchant.clone(),
            raw_text: merchant,
            booking_type: None,
        }
    }
}
