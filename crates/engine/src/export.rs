//! The CSV export, in the dialect of the German banks, which German spreadsheets and this app's
//! import read: semicolons, decimal commas, day-first dates, CRLF.

use std::{collections::HashMap, fs, path::Path};

use jiff::civil::Date;
use vault_protocol::CommandError;
use vault_store::{Transaction, Vault};

use crate::{Engine, EngineResult, error::StepResult, lookup::transaction};

/// Without it, a German Excel reads the file as Latin-1 and garbles every umlaut.
const BYTE_ORDER_MARK: &str = "\u{feff}";

/// How many columns an export has.
pub const EXPORT_COLUMNS: usize = 8;

impl Engine {
    /// Writes transactions to a CSV file, in the order given. The `columns` are the titles of
    /// booking date, value date, account, counterparty, purpose, booking type, amount and category.
    pub fn export_transactions(
        &self,
        path: &Path,
        transaction_ids: &[String],
        columns: &[String; EXPORT_COLUMNS],
    ) -> EngineResult<()> {
        let lines = self.read(|vault| lines(vault, transaction_ids))?;
        let text = csv_text(columns, &lines);
        fs::write(path, format!("{BYTE_ORDER_MARK}{text}")).map_err(|error| {
            CommandError::FileNotWritten {
                detail: error.to_string(),
            }
        })
    }
}

type Line = [String; EXPORT_COLUMNS];

fn lines(vault: &Vault, transaction_ids: &[String]) -> StepResult<Vec<Line>> {
    let accounts: HashMap<String, String> = vault
        .accounts()?
        .into_iter()
        .map(|account| (account.id, account.name))
        .collect();
    let categories: HashMap<String, String> = vault
        .categories()?
        .into_iter()
        .map(|category| (category.id, category.name))
        .collect();
    transaction_ids
        .iter()
        .map(|id| {
            let transaction = transaction(vault, id)?;
            let account = accounts.get(&transaction.account_id);
            let category = transaction
                .category_id
                .as_ref()
                .and_then(|id| categories.get(id));
            Ok(line(&transaction, account, category))
        })
        .collect()
}

fn line(transaction: &Transaction, account: Option<&String>, category: Option<&String>) -> Line {
    let text = |value: Option<&String>| value.map_or_default(|text| defused(text));
    [
        german_date(transaction.booking_date),
        transaction.value_date.map_or_default(german_date),
        text(account),
        text(transaction.counterparty.as_ref()),
        defused(&transaction.purpose),
        text(transaction.booking_type.as_ref()),
        german_amount(transaction.amount_cents),
        text(category),
    ]
}

fn csv_text(columns: &Line, lines: &[Line]) -> String {
    std::iter::once(columns)
        .chain(lines)
        .map(|line| {
            let fields: Vec<String> = line.iter().map(|field| quoted(field)).collect();
            fields.join(";") + "\r\n"
        })
        .collect()
}

fn german_date(date: Date) -> String {
    format!("{:02}.{:02}.{:04}", date.day(), date.month(), date.year())
}

fn german_amount(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let size = cents.unsigned_abs();
    format!("{sign}{},{:02}", size / 100, size % 100)
}

/// Keeps a spreadsheet from running a text as a formula. Whoever sends money chooses its purpose,
/// so it cannot be trusted (CWE-1236).
fn defused(text: &str) -> String {
    let prefix = if text.starts_with(['=', '+', '-', '@']) {
        "'"
    } else {
        ""
    };
    format!("{prefix}{text}")
}

fn quoted(field: &str) -> String {
    if field.contains([';', '"', '\n', '\r']) {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;
    use vault_import::CsvDocument;

    use super::*;

    fn columns() -> Line {
        [
            "Buchungsdatum",
            "Wertstellung",
            "Konto",
            "Zahlungspartner",
            "Verwendungszweck",
            "Art",
            "Betrag",
            "Kategorie",
        ]
        .map(str::to_owned)
    }

    fn purchase(counterparty: &str, purpose: &str) -> Line {
        let transaction = Transaction {
            id: "t".to_owned(),
            account_id: "a".to_owned(),
            booking_date: date(2026, 6, 1),
            value_date: None,
            amount_cents: -1160,
            currency: "EUR".to_owned(),
            counterparty: Some(counterparty.to_owned()),
            purpose: purpose.to_owned(),
            booking_type: None,
            category_id: None,
            category_source: None,
            suggested_category_id: None,
            import_batch_id: None,
            dedup_hash: String::new(),
            created_at: 0,
        };
        line(&transaction, Some(&"Giro".to_owned()), None)
    }

    #[test]
    fn a_line_has_german_dates_and_amounts() {
        let text = csv_text(&columns(), &[purchase("REWE", "Einkauf")]);
        assert_eq!(
            text,
            "Buchungsdatum;Wertstellung;Konto;Zahlungspartner;Verwendungszweck;Art;Betrag;Kategorie\r\n\
             01.06.2026;;Giro;REWE;Einkauf;;-11,60;\r\n"
        );
    }

    #[test]
    fn amounts_are_exact_down_to_the_smallest_number() {
        for (cents, text) in [
            (0, "0,00"),
            (5, "0,05"),
            (-5, "-0,05"),
            (123_456_789, "1234567,89"),
            (i64::MIN, "-92233720368547758,08"),
        ] {
            assert_eq!(german_amount(cents), text);
        }
    }

    #[test]
    fn a_text_that_a_spreadsheet_would_run_is_defused() {
        for formula in ["=1+1", "+49 170", "-5", "@SUM(A1)"] {
            assert_eq!(defused(formula), format!("'{formula}"));
        }
        assert_eq!(defused("REWE =1"), "REWE =1");
        assert_eq!(defused(""), "");
    }

    #[test]
    fn the_import_reads_every_field_back() {
        let line = purchase("Müller; \"Söhne\"", "Zeile 1\nZeile 2; \"x\"");
        let text = format!(
            "{BYTE_ORDER_MARK}{}",
            csv_text(&columns(), std::slice::from_ref(&line))
        );
        let document = CsvDocument::from_bytes(text.as_bytes());
        assert_eq!(document.rows, [columns().to_vec(), line.to_vec()]);
    }
}
