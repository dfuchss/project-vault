//! The JSON form of parsed files, as in `fixtures/golden/import.json`.

use serde_json::{Value, json};
use vault_import::{
    DepotImport, ImportError, ParsedTransaction, PdfDocument, SourceDocument, StatementImport,
    StatementKind, coarse_key, content_hash, import_depot, import_statement,
};
use vault_protocol::Bank;

/// Parses a document as an account statement, else as a Depot. Errors are reduced to a name.
pub(crate) fn parsed(document: &SourceDocument) -> Value {
    let error = |name: &str| json!({ "error": name });
    match import_statement(document, StatementKind::ALL, Bank::ALL) {
        Ok(import) => json!({ "statement": statement(&import) }),
        Err(ImportError::Unsupported) => match import_depot(document, Bank::ALL) {
            Ok(import) => json!({ "depot": depot(&import) }),
            Err(ImportError::Unsupported) => error("unsupported"),
            Err(_) => error("failed"),
        },
        Err(_) => error("failed"),
    }
}

pub(crate) fn lines(document: &PdfDocument) -> Value {
    let lines = document.lines().iter().map(|line| {
        let tokens = line.tokens.iter();
        let tokens: Vec<Value> = tokens
            .map(|token| json!({ "text": token.text, "x": token.x, "width": token.width }))
            .collect();
        json!({ "y": line.y, "tokens": tokens })
    });
    lines.collect()
}

pub(crate) fn transaction(transaction: &ParsedTransaction) -> Value {
    json!({
        "bookingDate": transaction.booking_date.to_string(),
        "valueDate": transaction.value_date.map(|date| date.to_string()),
        "amountCents": transaction.amount_cents,
        "counterparty": transaction.counterparty,
        "purpose": transaction.purpose,
        "rawText": transaction.raw_text,
        "bookingType": transaction.booking_type,
        "contentHash": content_hash(transaction),
        "coarseKey": coarse_key(transaction.booking_date, transaction.amount_cents),
    })
}

fn statement(import: &StatementImport) -> Value {
    let (statement, balance) = (&import.statement, &import.balance);
    json!({
        "templateId": statement.template_id,
        "kind": match statement.kind {
            StatementKind::Giro => "GIRO",
            StatementKind::CreditCard => "CREDIT_CARD",
            StatementKind::Depot => "DEPOT",
        },
        "institution": statement.institution,
        "accountRef": statement.account_ref,
        "iban": statement.iban,
        "statementNumber": statement.statement_number,
        "periodStart": statement.period_start.map(|date| date.to_string()),
        "periodEnd": statement.period_end.map(|date| date.to_string()),
        "currency": statement.currency,
        "openingBalanceCents": statement.opening_balance_cents,
        "closingBalanceCents": statement.closing_balance_cents,
        "transactions": statement.transactions.iter().map(transaction).collect::<Value>(),
        "check": {
            "sumCents": balance.sum_cents,
            "computedClosingCents": balance.computed_closing_cents,
            "differenceCents": balance.difference_cents,
            "ok": balance.ok,
            "verifiable": balance.verifiable(),
        },
    })
}

fn depot(import: &DepotImport) -> Value {
    let (statement, check) = (&import.statement, &import.check);
    let positions = statement.positions.iter().map(|position| {
        json!({
            "name": position.name,
            "isin": position.isin,
            "wkn": position.wkn,
            "quantity": position.quantity.to_string(),
            "priceText": position.price_text,
            "marketValueCents": position.market_value_cents,
            "currency": position.currency,
        })
    });
    json!({
        "templateId": statement.template_id,
        "institution": statement.institution,
        "depotNumber": statement.depot_number,
        "valuationDate": statement.valuation_date.map(|date| date.to_string()),
        "currency": statement.currency,
        "totalValueCents": statement.total_value_cents,
        "statedPositionCount": statement.stated_position_count,
        "positions": positions.collect::<Value>(),
        "check": {
            "sumOfPositionsCents": check.sum_of_positions_cents,
            "differenceCents": check.difference_cents,
            "positionCountOk": check.position_count_ok,
            "ok": check.ok,
        },
    })
}

/// How the tokens of a document differ from those of the reference.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct LineDifferences {
    pub(crate) reference_tokens: usize,
    /// Tokens (or whole lines) that only one side has, or that differ in their text.
    pub(crate) texts: usize,
    /// Tokens or lines whose position or width differs by more than a rounding error.
    pub(crate) positions: usize,
}

impl LineDifferences {
    pub(crate) fn between(reference: &Value, actual: &Value) -> Self {
        let mut differences = Self::default();
        let (reference, actual) = (elements(reference), elements(actual));
        for index in 0..reference.len().max(actual.len()) {
            let (expected, found) = (reference.get(index), actual.get(index));
            let tokens =
                |line: Option<&Value>| line.map_or(vec![], |line| elements(&line["tokens"]));
            let (expected_tokens, found_tokens) = (tokens(expected), tokens(found));
            differences.reference_tokens += expected_tokens.len();
            differences.positions += usize::from(!is_near(expected, found, "y"));
            for index in 0..expected_tokens.len().max(found_tokens.len()) {
                let (expected, found) = (expected_tokens.get(index), found_tokens.get(index));
                let is_same_text = match (expected, found) {
                    (Some(expected), Some(found)) => expected["text"] == found["text"],
                    _ => false,
                };
                let is_same_place =
                    is_near(expected, found, "x") && is_near(expected, found, "width");
                differences.texts += usize::from(!is_same_text);
                differences.positions += usize::from(is_same_text && !is_same_place);
            }
        }
        differences
    }
}

fn elements(value: &Value) -> Vec<Value> {
    value.as_array().cloned().unwrap_or_default()
}

fn is_near(expected: Option<&Value>, found: Option<&Value>, key: &str) -> bool {
    let number = |value: Option<&Value>| value.and_then(|value| value[key].as_f64());
    match (number(expected), number(found)) {
        (Some(expected), Some(found)) => (expected - found).abs() < 0.001,
        _ => false,
    }
}
