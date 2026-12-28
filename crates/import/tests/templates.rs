//! The statement layouts, on fictional documents with the column geometry of the real ones.

// The lint exception for tests does not cover their helper functions.
#![allow(clippy::unwrap_used)]

use jiff::civil::{Date, date};
use vault_import::{
    CsvDocument, DepotImport, ImportError, PdfDocument, PdfLine, PdfToken, SourceDocument,
    StatementImport, StatementKind, import_depot, import_statement,
};
use vault_protocol::Bank;

const GIRO_CSV: &str = r#""Girokonto";"DE00000000000000000000"

"Kontostand vom 07.08.2026:";"3.482,91 €"
""
"Buchungsdatum";"Wertstellung";"Status";"Zahlungspflichtige*r";"Zahlungsempfänger*in";"Verwendungszweck";"Umsatztyp";"IBAN";"Betrag (€)";"Gläubiger-ID";"Mandatsreferenz";"Kundenreferenz"
"07.08.26";"07.08.26";"Gebucht";"ISSUER";"Muster Supermarkt";"Kartenzahlung";"Ausgang";"DE00";"-27,84";"";"";"REF1"
"05.08.26";"05.08.26";"Vorgemerkt";"ACME";"Max Muster";"Pending";"Eingang";"DE00";"175";"";"";""
"01.08.26";"01.08.26";"Gebucht";"Muster GmbH Lohn";"Max Muster";"Gehalt";"Eingang";"DE00";"3.150,00";"";"";"REF3"
"#;

const VISA_CSV: &str = r#""Karte";"Visa Kreditkarte";"0000 •••• •••• 0000"
""
"Saldo vom 07.08.2026:";"-263,58 EUR"
""
"Belegdatum";"Wertstellung";"Status";"Beschreibung";"Umsatztyp";"Betrag (€)";"Fremdwährungsbetrag"
"02.08.26";"03.08.26";"Gebucht";"Muster Shop GmbH";"Onlinezahlung";"-72,65";""
"22.07.26";"23.07.26";"Gebucht";"Ausgleich Kreditkarte";"Lastschrift";"1.845,20";""
"20.07.26";"21.07.26";"Vorgemerkt";"Pending Shop";"Onlinezahlung";"-14,30";""
"#;

const DEPOT_CSV: &str = r#"Depotübersicht vom 07.08.2026 21:28
Kunde;Max Muster

Depotnummer;0000000000

ISIN;Wertpapiername;Stück/Nominale;Einheitskennzeichen;Einstandskurs;Währung;Einstandswert;Währung;Bewertungskurs;Währung;Zeit;Handelsplatz;Kurswert;Währung;Gewinn/Verlust;Währung;Gewinn/Verlust (%)
US0000000001;MUSTER CORP DL-,01;10;Stück;150,00;EUR;1.500,00;EUR;173,00;EUR;21:28 Uhr;Direkthandel;1.730,00;EUR;230,00;EUR;15,33%
IE0000000002;MUSTER WORLD ETF;5,5000;Stück;90,00;EUR;495,00;EUR;120,00;EUR;21:28 Uhr;Direkthandel;660,00;EUR;165,00;EUR;33,33%
"";;;;;Depot-Gesamtwert;1.995,00;EUR;;;;;2.390,00;EUR;395,00;EUR;19,80%
"#;

fn csv(text: &str) -> SourceDocument {
    SourceDocument::Csv(CsvDocument::from_text(text))
}

/// A PDF from the lines of its tokens: x position and text.
fn pdf(lines: &[&[(f32, &str)]]) -> SourceDocument {
    let token = |&(x, text): &(f32, &str)| PdfToken {
        text: text.to_owned(),
        x,
        width: 5.0,
    };
    let lines = (0_u8..).zip(lines);
    let lines = lines.map(|(y, tokens)| PdfLine::new(y.into(), tokens.iter().map(token).collect()));
    SourceDocument::Pdf(PdfDocument::new(lines.collect()))
}

fn statement(document: &SourceDocument) -> StatementImport {
    import_statement(document, StatementKind::ALL, Bank::ALL).unwrap()
}

fn depot(document: &SourceDocument) -> DepotImport {
    import_depot(document, Bank::ALL).unwrap()
}

/// Booking date, amount and counterparty of each transaction.
fn bookings(import: &StatementImport) -> Vec<(Date, i64, &str)> {
    let transactions = import.statement.transactions.iter();
    transactions
        .map(|t| {
            let counterparty = t.counterparty.as_deref().unwrap_or_default();
            (t.booking_date, t.amount_cents, counterparty)
        })
        .collect()
}

const GIRO_COLUMNS: &[(f32, &str)] = &[
    (71.0, "Datum"),
    (123.0, "Erläuterung"),
    (394.0, "Betrag Soll EUR"),
    (486.0, "Betrag Haben EUR"),
];

#[test]
fn giro_pdf_has_debits_and_credits() {
    let import = statement(&pdf(&[
        &[(43.0, "Deutsche Kreditbank AG")],
        &[(68.0, "Kontoauszug 3/2026"), (512.0, "Seite 1 von 1")],
        &[(68.0, "Girokonto 12345678, DE02 1203 0000 0000 0000 00")],
        GIRO_COLUMNS,
        &[
            (123.0, "Kontostand am 03.07.2026, Auszug Nr. 2"),
            (498.0, "850,00"),
        ],
        &[
            (70.0, "06.07.2026"),
            (123.0, "Kartenzahlung"),
            (403.0, "-47,50"),
        ],
        &[(123.0, "REWE SAGT DANKE, MUSTERSTADT")],
        &[
            (70.0, "07.07.2026"),
            (123.0, "Lohn/Gehalt"),
            (490.0, "1.234,00"),
        ],
        &[(123.0, "ARBEITGEBER GMBH")],
        &[
            (123.0, "Kontostand am 04.08.2026 um 18:04 Uhr"),
            (498.0, "2.036,50"),
        ],
    ]));
    assert_eq!(import.statement.kind, StatementKind::Giro);
    assert_eq!(import.statement.institution, "DKB");
    assert_eq!(import.statement.opening_balance_cents, Some(85_000));
    assert_eq!(import.statement.closing_balance_cents, Some(203_650));
    assert_eq!(
        bookings(&import),
        [
            (date(2026, 7, 6), -4_750, "REWE SAGT DANKE, MUSTERSTADT"),
            (date(2026, 7, 7), 123_400, "ARBEITGEBER GMBH"),
        ]
    );
    assert!(import.balance.ok);
}

/// Signs follow the amount, and a foreign amount and its rate stand before the one in euros.
#[test]
fn visa_pdf_has_signs_and_foreign_amounts() {
    let import = statement(&pdf(&[
        &[(354.0, "www.DKB.de")],
        &[
            (40.0, "Ihre Abrechnung vom 01.06.2026 bis 30.06.2026"),
            (356.0, "DKB-VISA-Card:"),
            (482.0, "4930 00XX XXX"),
        ],
        &[
            (82.0, "01.06.26"),
            (125.0, "Saldo letzte Abrechnung"),
            (535.0, "212,00"),
            (573.0, "-"),
        ],
        &[
            (43.0, "02.06.26"),
            (82.0, "03.06.26"),
            (125.0, "REWE"),
            (542.0, "63,50"),
            (573.0, "-"),
        ],
        &[
            (43.0, "05.06.26"),
            (82.0, "06.06.26"),
            (125.0, "Ausgleich"),
            (535.0, "150,00"),
            (573.0, "+"),
        ],
        &[
            (43.0, "10.06.26"),
            (82.0, "11.06.26"),
            (125.0, "CLOUD* SERVICE,"),
            (302.0, "USD"),
            (400.0, "17,82"),
            (480.0, "1,1000"),
            (552.0, "16,20"),
            (573.0, "-"),
        ],
        &[(125.0, "EXAMPLE.COM")],
        &[(125.0, "Neuer Saldo"), (535.0, "141,70"), (573.0, "-")],
        &[(40.0, "Sehr geehrter Herr Mustermann")],
    ]));
    assert_eq!(import.statement.kind, StatementKind::CreditCard);
    assert_eq!(import.statement.opening_balance_cents, Some(-21_200));
    assert_eq!(import.statement.closing_balance_cents, Some(-14_170));
    let amounts: Vec<i64> = bookings(&import).iter().map(|booking| booking.1).collect();
    assert_eq!(amounts, [-6_350, 15_000, -1_620]);
    assert_eq!(bookings(&import)[2].2, "CLOUD* SERVICE, EXAMPLE.COM");
    assert!(import.balance.ok);
}

#[test]
fn savings_pdf_states_the_value_date_in_the_text() {
    let import = statement(&pdf(&[
        &[(43.0, "Deutsche Kreditbank AG")],
        &[(68.0, "Kontoauszug 6/2026")],
        &[(68.0, "Tagesgeld 12345678, DE21 1203 0000 0000 0000 00")],
        GIRO_COLUMNS,
        &[
            (123.0, "Kontostand am 03.07.2026, Auszug Nr. 5"),
            (498.0, "1.750,00"),
        ],
        &[
            (70.0, "30.07.2026Echtzeitüberweisung"),
            (130.0, "/ Wert: 29.07.2026"),
            (403.0, "-620,00"),
        ],
        &[(123.0, "Max Mustermann DATUM 29.07.2026, 21.14 UHR")],
        &[
            (123.0, "Kontostand am 04.08.2026 um 18:04 Uhr"),
            (498.0, "1.130,00"),
        ],
    ]));
    assert_eq!(import.statement.kind, StatementKind::Giro);
    assert_eq!(
        bookings(&import),
        [(date(2026, 7, 30), -62_000, "Max Mustermann")]
    );
    let transaction = &import.statement.transactions[0];
    assert_eq!(
        transaction.booking_type.as_deref(),
        Some("Echtzeitüberweisung")
    );
    assert_eq!(transaction.value_date, Some(date(2026, 7, 29)));
    assert!(import.balance.ok);
}

/// Kerning can look like a space or a column gap within a word. A strict date match would drop
/// the booking and add its details to the previous one.
#[test]
fn giro_pdf_tolerates_stray_spaces() {
    let import = statement(&pdf(&[
        &[(43.0, "Deutsche Kreditbank AG")],
        &[(68.0, "Kontoauszug 10/2026")],
        &[(68.0, "G  irokonto 12345678, DE02 1203 0000 0000 0000 00")],
        GIRO_COLUMNS,
        &[
            (123.0, "Kontostand am 04.09.2026, Auszug Nr.    9"),
            (498.0, "500,00"),
        ],
        &[(70.0, "01.10.2026Basislastschrift"), (403.0, "-40,00")],
        &[(123.0, "STROMVERSORGER GMBH Abschlag")],
        &[(69.0, "0 2.10.2026Kartenzahlung"), (403.0, "-12,00")],
        &[(123.0, "BAECKEREI.MUSTER/Musterstadt/../DE")],
        &[(123.0, "2026-10-01T08:15 Debitk.00 2099-12 Zahl.System VISA")],
        &[
            (69.0, "0"),
            (76.0, "3.10.2026Zahlungseingang"),
            (505.0, "30,00"),
        ],
        &[(123.0, "Erika Musterfrau Rueckzahlung")],
        &[
            (123.0, "Kontostand am 03.10.2026 um 18:05 Uhr"),
            (498.0, "478,00"),
        ],
    ]));
    assert_eq!(import.statement.account_ref.as_deref(), Some("12345678"));
    assert_eq!(
        import.statement.iban.as_deref(),
        Some("DE02120300000000000000")
    );
    let bookings = bookings(&import);
    assert_eq!(bookings.len(), 3);
    assert_eq!(
        bookings[1..],
        [
            (
                date(2026, 10, 2),
                -1_200,
                "BAECKEREI.MUSTER/Musterstadt/../DE"
            ),
            (date(2026, 10, 3), 3_000, "Erika Musterfrau Rueckzahlung"),
        ]
    );
    let transactions = &import.statement.transactions;
    assert_eq!(
        transactions[0].purpose,
        "Basislastschrift | STROMVERSORGER GMBH Abschlag"
    );
    assert_eq!(
        transactions[1].booking_type.as_deref(),
        Some("Kartenzahlung")
    );
    assert_eq!(transactions[1].value_date, Some(date(2026, 10, 1)));
    assert!(import.balance.ok);
}

#[test]
fn depot_pdf_has_positions_and_a_total() {
    let import = depot(&pdf(&[
        &[(67.0, "ING-DiBa AG   60628 Frankfurt am Main")],
        &[(330.0, "Direkt-Depot Nr.:"), (470.0, "123")],
        &[(67.0, "Depotauszug per 31.03.2026")],
        &[
            (67.0, "Stücke/Nominale"),
            (180.0, "Wertpapier-Informationen"),
            (414.0, "Kurs"),
            (506.0, "Kurswert"),
        ],
        &[
            (67.0, "10"),
            (152.0, "Stück"),
            (180.0, "ACME AG"),
            (389.0, "63,00 EUR"),
            (495.0, "630,00 EUR"),
        ],
        &[(180.0, "Inhaber-Aktien o.N.")],
        &[(180.0, "ISIN (WKN):"), (248.0, "DE0001234567 (ABC123)")],
        &[
            (67.0, "2,50000"),
            (152.0, "Stück"),
            (180.0, "WORLD ETF"),
            (379.0, "184,0000 EUR"),
            (490.0, "460,00 EUR"),
        ],
        &[(180.0, "ISIN (WKN):"), (248.0, "IE0009999999 (XYZ999)")],
        &[(180.0, "Verwahrart:"), (248.0, "Wertpapierrechnung")],
        &[
            (67.0, "Anzahl Posten: 2"),
            (248.0, "Gesamtkurswert"),
            (481.0, "1.090,00 EUR"),
        ],
    ]));
    let statement = &import.statement;
    assert_eq!(statement.institution, "ING");
    assert_eq!(statement.depot_number.as_deref(), Some("123"));
    assert_eq!(statement.valuation_date, Some(date(2026, 3, 31)));
    assert_eq!(statement.total_value_cents, Some(109_000));
    let [acme, etf] = statement.positions.as_slice() else {
        panic!("expected two positions");
    };
    assert!(acme.name.contains("ACME AG"));
    assert_eq!(
        (acme.isin.as_deref(), acme.wkn.as_deref()),
        (Some("DE0001234567"), Some("ABC123"))
    );
    assert_eq!(
        (acme.quantity.to_string().as_str(), acme.market_value_cents),
        ("10", 63_000)
    );
    assert_eq!(etf.quantity.to_string(), "2.50000");
    assert_eq!(etf.price_text.as_deref(), Some("184,0000 EUR"));
    assert!(import.check.ok);
}

#[test]
fn giro_csv_skips_pending_rows_and_names_the_other_party() {
    let import = statement(&csv(GIRO_CSV));
    assert_eq!(
        import.statement.iban.as_deref(),
        Some("DE00000000000000000000")
    );
    assert_eq!(import.statement.closing_balance_cents, Some(348_291));
    assert_eq!(import.statement.period_end, Some(date(2026, 8, 7)));
    assert_eq!(
        bookings(&import),
        [
            (date(2026, 8, 7), -2_784, "Muster Supermarkt"),
            (date(2026, 8, 1), 315_000, "Muster GmbH Lohn"),
        ]
    );
    assert!(!import.balance.verifiable());
}

#[test]
fn savings_csv_is_a_giro_statement() {
    let import = statement(&csv(&GIRO_CSV.replace("Girokonto", "Tagesgeld")));
    assert_eq!(import.statement.kind, StatementKind::Giro);
}

/// The settlement date is the booking date, as in the PDF of the same card.
#[test]
fn visa_csv_books_on_the_settlement_date() {
    let import = statement(&csv(VISA_CSV));
    assert_eq!(import.statement.closing_balance_cents, Some(-26_358));
    assert_eq!(
        bookings(&import)[0],
        (date(2026, 8, 3), -7_265, "Muster Shop GmbH")
    );
    assert_eq!(bookings(&import)[1].1, 184_520);
    assert_eq!(import.statement.transactions.len(), 2);
    let value_date = import.statement.transactions[0].value_date;
    assert_eq!(value_date, Some(date(2026, 8, 2)));
}

#[test]
fn depot_csv_has_positions_and_a_total() {
    let import = depot(&csv(DEPOT_CSV));
    assert_eq!(import.statement.valuation_date, Some(date(2026, 8, 7)));
    assert_eq!(import.statement.total_value_cents, Some(239_000));
    let position = &import.statement.positions[0];
    assert_eq!(position.isin.as_deref(), Some("US0000000001"));
    assert_eq!(position.market_value_cents, 173_000);
    assert_eq!(position.price_text.as_deref(), Some("173,00 EUR"));
    assert!(import.check.ok);
}

#[test]
fn statements_of_another_bank_are_rejected() {
    let giro = import_statement(&csv(GIRO_CSV), StatementKind::ALL, &[Bank::Ing]);
    assert!(matches!(
        giro,
        Err(ImportError::WrongBank {
            found: Bank::Dkb,
            ..
        })
    ));
    let depot = import_depot(&csv(DEPOT_CSV), &[Bank::Dkb]);
    assert!(matches!(
        depot,
        Err(ImportError::WrongBank {
            found: Bank::Ing,
            ..
        })
    ));
}

#[test]
fn a_card_statement_does_not_go_into_a_giro_account() {
    let import = |accepted| import_statement(&csv(VISA_CSV), &[accepted], &[Bank::Dkb]);
    assert!(matches!(
        import(StatementKind::Giro),
        Err(ImportError::WrongKind {
            found: StatementKind::CreditCard,
            ..
        })
    ));
    assert!(import(StatementKind::CreditCard).is_ok());
}
