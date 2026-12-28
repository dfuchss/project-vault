//! The bank exports the demo vaults are filled with, in the formats the app imports.

use std::fmt::Write;

use jiff::civil::Date;

/// A booking of a demo account.
#[derive(Debug, Clone)]
pub(super) struct Booking {
    pub(super) date: Date,
    pub(super) amount_cents: i64,
    pub(super) counterparty: String,
    pub(super) purpose: String,
}

impl Booking {
    pub(super) fn new(date: Date, amount_cents: i64, counterparty: &str, purpose: &str) -> Self {
        Self {
            date,
            amount_cents,
            counterparty: counterparty.to_owned(),
            purpose: purpose.to_owned(),
        }
    }
}

/// A position of a Depot: ISIN, name, quantity and price in cents.
pub(super) type Position = (&'static str, &'static str, i64, i64);

fn german_date(date: Date) -> String {
    format!("{:02}.{:02}.{}", date.day(), date.month(), date.year())
}

/// Cents as `-1234,56`.
fn amount(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let cents = cents.unsigned_abs();
    format!("{sign}{},{:02}", cents / 100, cents % 100)
}

/// The DKB "Umsatzliste" of a current or savings account.
pub(super) fn account_export(
    kind: &str,
    day: Date,
    balance_cents: i64,
    bookings: &[Booking],
) -> String {
    let day = german_date(day);
    let balance = amount(balance_cents);
    let mut text = format!(
        "\"{kind}\";\"\"\n\"Kontostand vom {day}:\";\"{balance} €\"\n\
         \"Buchungsdatum\";\"Wertstellung\";\"Status\";\"Zahlungspflichtige*r\";\
         \"Zahlungsempfänger*in\";\"Verwendungszweck\";\"Umsatztyp\";\"IBAN\";\"Betrag (€)\"\n"
    );
    for booking in bookings {
        let date = german_date(booking.date);
        let (direction, payer, recipient) = if booking.amount_cents < 0 {
            ("Ausgang", "", booking.counterparty.as_str())
        } else {
            ("Eingang", booking.counterparty.as_str(), "")
        };
        let purpose = &booking.purpose;
        let value = amount(booking.amount_cents);
        let _ = writeln!(
            text,
            "\"{date}\";\"{date}\";\"Gebucht\";\"{payer}\";\"{recipient}\";\"{purpose}\";\
             \"{direction}\";\"\";\"{value}\""
        );
    }
    text
}

/// The DKB "Umsatzliste" of a Visa card.
pub(super) fn card_export(day: Date, balance_cents: i64, bookings: &[Booking]) -> String {
    let day = german_date(day);
    let balance = amount(balance_cents);
    let mut text = format!(
        "\"Karte\";\"Visa Karte\";\"4930 •••• 1234\"\n\"Saldo vom {day}:\";\"{balance} €\"\n\
         \"Belegdatum\";\"Wertstellung\";\"Status\";\"Beschreibung\";\"Umsatztyp\";\"Betrag (€)\"\n"
    );
    for booking in bookings {
        let date = german_date(booking.date);
        let (description, value) = (&booking.counterparty, amount(booking.amount_cents));
        let _ = writeln!(
            text,
            "\"{date}\";\"{date}\";\"Gebucht\";\"{description}\";\"Im Geschäft\";\"{value}\""
        );
    }
    text
}

/// The ING "Depotübersicht".
pub(super) fn depot_export(day: Date, positions: &[Position]) -> String {
    let mut text = format!(
        "\"Depotübersicht {}\"\n\"Depotnummer\";\"8012345678\"\n\
         \"ISIN\";\"Wertpapiername\";\"Stück/Nominale\";\"Einheit\";\"Einstandskurs\";\
         \"Währung\";\"Einstandswert\";\"Währung\";\"Kurs\";\"Währung\";\"Kursdatum\";\
         \"Börse\";\"Kurswert\";\"Währung\"\n",
        german_date(day)
    );
    let mut total = 0;
    for &(isin, name, quantity, price_cents) in positions {
        let value = quantity * price_cents;
        total += value;
        let (price, value) = (amount(price_cents), amount(value));
        let _ = writeln!(
            text,
            "\"{isin}\";\"{name}\";\"{quantity}\";\"Stück\";\"\";\"\";\"\";\"\";\
             \"{price}\";\"EUR\";\"\";\"\";\"{value}\";\"EUR\""
        );
    }
    let total = amount(total);
    let _ = writeln!(
        text,
        "\"\";\"\";\"\";\"\";\"\";\"Depot-Gesamtwert\";\"\";\"\";\"\";\"\";\"\";\"\";\
         \"{total}\";\"EUR\""
    );
    text
}
