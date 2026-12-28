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
    text::{is_whitespace, join_non_blank, non_blank, trim},
};

/// The DKB account statement ("Kontoauszug") of current and savings accounts.
///
/// Columns: date at about x 70, description at 123, then the "Betrag Soll" (debit) and "Betrag
/// Haben" (credit) amounts. An amount is a debit if its centre is left of the middle between the
/// two headers. A transaction starts on a line with a date in the date column; the indented lines
/// below it are details.
///
/// The date, the booking type and the value date are often one token, for example
/// `15.07.2026Echtzeitüberweisung / Wert: 14.07.2026`. Sometimes an amount is on its own line just
/// above its date line. And a kerning gap can read as a space (`0 2.10.2026Kartenzahlung`,
/// `G  irokonto`), so the date and the account kind match with stray spaces.
pub(crate) const TEMPLATE: Template<ParsedStatement> = Template {
    bank: Bank::Dkb,
    kind: StatementKind::Giro,
    parser: Parser::Pdf { matches, parse },
};

static DATE_COLUMN: LazyLock<Regex> = LazyLock::new(|| {
    let digit = r"[0-9](?-u:\s)*";
    pattern(&format!(
        r"^({digit}{digit}\.(?-u:\s)*{digit}{digit}\.(?-u:\s)*{digit}{digit}{digit}[0-9])(.*)$"
    ))
});
static VALUE_DATE: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"Wert:(?-u:\s)*([0-9]{2}\.[0-9]{2}\.[0-9]{4})"));
static VALUE_DATE_CLAUSE: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"/?(?-u:\s)*Wert:(?-u:\s)*[0-9]{2}\.[0-9]{2}\.[0-9]{4}"));
static DETAIL_DATE: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"DATUM(?-u:\s)*([0-9]{2}\.[0-9]{2}\.[0-9]{4})"));
static ISO_DATE: LazyLock<Regex> = LazyLock::new(|| pattern(r"([0-9]{4}-[0-9]{2}-[0-9]{2})T"));
static ISO_TIMESTAMP_TAIL: LazyLock<Regex> =
    LazyLock::new(|| pattern(r" [0-9]{4}-[0-9]{2}-[0-9]{2}T.*$"));
static STATEMENT_NUMBER: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"Kontoauszug(?-u:\s)+([0-9]+/[0-9]{4})"));
static OPENING_BALANCE: LazyLock<Regex> = LazyLock::new(|| pattern("Kontostand am .*Auszug Nr"));
static CLOSING_BALANCE: LazyLock<Regex> = LazyLock::new(|| pattern("Kontostand am .*Uhr"));
static ACCOUNT: LazyLock<Regex> = LazyLock::new(|| {
    let kinds = ["Girokonto", "Tagesgeld", "Festgeld", "Geldmarktkonto"].map(|kind| {
        let letters: Vec<String> = kind.chars().map(String::from).collect();
        letters.join(r"(?-u:\s)*")
    });
    pattern(&format!(
        r"(?:{})(?-u:\s)+([^\t\n\x0B\x0C\r ]+),(?-u:\s)*(DE[0-9 ]{{6,}})",
        kinds.join("|")
    ))
});

fn matches(document: &PdfDocument) -> bool {
    let text = document.text();
    // A card statement says "Betrag in EUR" instead.
    [
        "Deutsche Kreditbank",
        "Kontostand am",
        "Betrag Soll",
        "Betrag Haben",
    ]
    .iter()
    .all(|signature| text.contains(signature))
}

fn parse(document: &PdfDocument) -> Result<ParsedStatement, ImportError> {
    let columns = Columns::locate(document.lines())?;
    let text = document.text().replace('\n', " ");
    let account = ACCOUNT.captures(&text);
    let bookings = read_bookings(document.lines(), &columns)?;
    Ok(ParsedStatement {
        template_id: "dkb-giro",
        kind: StatementKind::Giro,
        institution: "DKB",
        account_ref: account.as_ref().map(|captures| captures[1].to_owned()),
        iban: account.map(|captures| captures[2].replace(' ', "").chars().take(22).collect()),
        statement_number: captured(&STATEMENT_NUMBER, &text),
        period_start: bookings.period_start,
        period_end: bookings.period_end,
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

/// The column positions of the header row.
struct Columns {
    description_x: f32,
    /// Debits are left of this, credits right.
    divider_x: f32,
}

impl Columns {
    fn locate(lines: &[PdfLine]) -> Result<Self, ImportError> {
        let header = lines
            .iter()
            .find(|line| line.text.contains("Betrag Soll") && line.text.contains("Betrag Haben"))
            .ok_or(ImportError::MissingHeader)?;
        let x_of = |condition: &dyn Fn(&str) -> bool| {
            let token = header.tokens.iter().find(|token| condition(&token.text));
            token.map(|token| token.x)
        };
        let debit_x = x_of(&|text| text.contains("Soll")).ok_or(ImportError::MissingHeader)?;
        let credit_x = x_of(&|text| text.contains("Haben")).ok_or(ImportError::MissingHeader)?;
        Ok(Self {
            description_x: x_of(&|text| text.starts_with("Erl")).unwrap_or(123.0),
            divider_x: f32::midpoint(debit_x, credit_x),
        })
    }

    fn date_text(&self, line: &PdfLine) -> String {
        let tokens = line.tokens.iter();
        let texts: Vec<&str> = tokens
            .filter(|token| token.x < self.description_x - 10.0)
            .map(|token| token.text.as_str())
            .collect();
        texts.join(" ")
    }

    /// The description without amounts.
    fn description(&self, line: &PdfLine) -> String {
        join_tokens(
            line.tokens
                .iter()
                .filter(|token| token.x >= self.description_x - 15.0 && !is_amount(&token.text)),
        )
    }

    fn amount(&self, line: &PdfLine) -> Result<Option<i64>, ImportError> {
        rightmost(line.tokens.iter().filter(|token| is_amount(&token.text)))
            .map(|token| self.signed_amount(token))
            .transpose()
    }

    fn signed_amount(&self, token: &PdfToken) -> Result<i64, ImportError> {
        let magnitude = amount_to_cents(&token.text)?.abs();
        let is_debit = token.x + token.width / 2.0 < self.divider_x;
        Ok(if is_debit { -magnitude } else { magnitude })
    }
}

#[derive(Default)]
struct Bookings {
    opening_cents: Option<i64>,
    closing_cents: Option<i64>,
    period_start: Option<Date>,
    period_end: Option<Date>,
    entries: Vec<Entry>,
}

struct Entry {
    booking_date: Date,
    value_date: Option<Date>,
    amount_cents: i64,
    booking_type: String,
    details: Vec<String>,
}

fn read_bookings(lines: &[PdfLine], columns: &Columns) -> Result<Bookings, ImportError> {
    let mut bookings = Bookings::default();
    // An amount on a line of its own, which belongs to the next transaction.
    let mut pending_amount = None;
    for line in lines {
        let amount = columns.amount(line)?;
        if bookings.opening_cents.is_none() && OPENING_BALANCE.is_match(&line.text) {
            bookings.opening_cents = amount;
            bookings.period_start = find_date(&line.text);
            continue;
        }
        if CLOSING_BALANCE.is_match(&line.text) {
            bookings.closing_cents = amount;
            bookings.period_end = find_date(&line.text);
            break;
        }
        let description = columns.description(line);
        if let Some(captures) = DATE_COLUMN.captures(&columns.date_text(line)) {
            if let Some(cents) = amount.or(pending_amount.take()) {
                let entry = Entry::start(&captures[1], &captures[2], &description, cents)?;
                bookings.entries.push(entry);
            }
        } else if amount.is_some() && description.is_empty() {
            pending_amount = amount;
        } else if let Some(entry) = bookings.entries.last_mut()
            && !description.is_empty()
        {
            entry.details.push(description);
        }
    }
    Ok(bookings)
}

impl Entry {
    /// Reads the first line of a transaction. The value date may be in the rest of the date token
    /// or in the description column.
    fn start(
        date: &str,
        rest: &str,
        description: &str,
        amount_cents: i64,
    ) -> Result<Self, ImportError> {
        let date: String = date.chars().filter(|&c| !is_whitespace(c)).collect();
        let first_line = join_non_blank([rest, description], " ");
        let booking_type = VALUE_DATE_CLAUSE.replace_all(&first_line, "");
        Ok(Self {
            booking_date: find_date(&date).ok_or(ImportError::InvalidDate)?,
            value_date: captured(&VALUE_DATE, &first_line).and_then(|date| find_date(&date)),
            amount_cents,
            booking_type: trim(trim(&booking_type).trim_matches('/')).to_owned(),
            details: Vec::new(),
        })
    }
}

impl From<Entry> for ParsedTransaction {
    fn from(entry: Entry) -> Self {
        let details = entry.details.iter().map(String::as_str);
        let purpose = join_non_blank(
            std::iter::once(entry.booking_type.as_str()).chain(details),
            " | ",
        );
        Self {
            booking_date: entry.booking_date,
            value_date: entry
                .value_date
                .or_else(|| entry.details.iter().find_map(|detail| detail_date(detail))),
            amount_cents: entry.amount_cents,
            counterparty: entry.details.first().and_then(|line| counterparty(line)),
            raw_text: purpose.clone(),
            purpose,
            booking_type: non_blank(&entry.booking_type),
        }
    }
}

/// The date of a card authorisation or transfer in a detail line.
fn detail_date(detail: &str) -> Option<Date> {
    captured(&ISO_DATE, detail)
        .and_then(|date| date.parse().ok())
        .or_else(|| find_date(&captured(&DETAIL_DATE, detail)?))
}

/// The first detail line without a trailing "DATUM …, … UHR" or card timestamp.
fn counterparty(line: &str) -> Option<String> {
    let name = line.split(" DATUM ").next().unwrap_or(line);
    non_blank(&ISO_TIMESTAMP_TAIL.replace(name, ""))
}
