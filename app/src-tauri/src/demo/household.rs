//! A household of two with eighteen months of bookings, February 2025 to July 2026. No two
//! bookings of an account share a day, so that the lists come out in the same order every time.

use std::path::Path;

use jiff::civil::{Date, date};
use vault_engine::Engine;
use vault_protocol::{AccountType, Cadence, ManualSeriesInput, TransactionRow};

use super::{
    account, failed, import,
    statements::{Booking, Position, account_export, card_export, depot_export},
};

const MONTHS: i16 = 18;
/// The bookings are imported in two files, those before and after this day.
const SECOND_IMPORT: Date = date(2026, 1, 1);
const LAST_DAY: Date = date(2026, 7, 30);

/// A day of the month with index `month`, 0 being February 2025.
fn day(month: i16, day: i8) -> Date {
    let months = month + 1;
    date(
        2025 + months / 12,
        i8::try_from(months % 12 + 1).unwrap_or(1),
        day,
    )
}

/// An amount that looks random: `base` plus up to `spread` cents, away from zero.
fn varied(base_cents: i64, spread: i64, month: i16, seed: i64) -> i64 {
    let extra = (i64::from(month) * 7919 + seed * 104_729) % spread;
    base_cents + extra * base_cents.signum()
}

pub(super) fn fill(engine: &Engine, folder: &Path) -> Result<(), String> {
    let anna = engine
        .add_profile("Anna", Some("#15616D"))
        .map_err(failed)?;
    let ben = engine.add_profile("Ben", Some("#E4572E")).map_err(failed)?;
    let both = [&anna, &ben];
    let giro = account(engine, "Girokonto", AccountType::Giro, &both)?;
    let savings = account(engine, "Tagesgeld", AccountType::Tagesgeld, &both)?;
    let card = account(engine, "Kreditkarte", AccountType::Kreditkarte, &[&anna])?;
    let depot = account(engine, "Depot", AccountType::Depot, &[&ben])?;

    let months = || 0..MONTHS;
    let history = [
        (
            &giro,
            "Girokonto",
            months().flat_map(giro_month).collect::<Vec<_>>(),
            431_807,
        ),
        (
            &savings,
            "Tagesgeld",
            months().flat_map(savings_month).collect(),
            1_284_650,
        ),
        (&card, "", months().flat_map(card_month).collect(), -38_417),
    ];
    for (account_id, kind, bookings, balance) in history {
        let (earlier, later): (Vec<_>, Vec<_>) = bookings
            .into_iter()
            .partition(|booking| booking.date < SECOND_IMPORT);
        for (name, last_day, part, balance) in [
            ("2025.csv", date(2025, 12, 31), earlier, balance - 87_420),
            ("2026.csv", LAST_DAY, later, balance),
        ] {
            let text = if kind.is_empty() {
                card_export(last_day, balance, &part)
            } else {
                account_export(kind, last_day, balance, &part)
            };
            let name = format!(
                "Umsatzliste_{}_{name}",
                if kind.is_empty() { "Visa" } else { kind }
            );
            import(engine, folder, account_id, &name, &text)?;
        }
    }
    fill_depot(engine, folder, &depot)?;
    correct(engine)?;
    add_insurance_series(engine)
}

/// A card payment or transfer of the current account.
fn booking(month: i16, of_month: i8, cents: i64, who: &str, what: &str) -> Booking {
    Booking::new(day(month, of_month), cents, who, what)
}

fn giro_month(month: i16) -> Vec<Booking> {
    let mut bookings = regular(month);
    bookings.extend(shopping(month));
    bookings.extend(occasional(month));
    bookings
}

/// Salaries, rent and contracts.
fn regular(month: i16) -> Vec<Booking> {
    let at = |of_month, cents, who, what| booking(month, of_month, cents, who, what);
    // The rent rises in January 2026.
    let rent = if day(month, 1) < SECOND_IMPORT {
        -115_000
    } else {
        -122_000
    };
    let mut bookings = vec![
        at(1, rent, "Hausverwaltung Lindenhof", "Miete Wohnung 12"),
        at(2, -1_099, "Spotify", "Spotify Premium Family"),
        at(4, -8_400, "Stadtwerke Auental", "Abschlag Strom"),
        at(6, -4_495, "Glasfaser Nord", "Internet Rechnung"),
        at(10, -40_000, "Anna und Ben", "Uebertrag Tagesgeld Sparen"),
        at(27, 214_000, "Klinikum Auental", "Lohn/Gehalt Ben Beispiel"),
        at(
            28,
            318_000,
            "Nordwerk Software GmbH",
            "Lohn/Gehalt Anna Beispiel",
        ),
    ];
    // The gym membership ends in February 2026.
    if month <= 12 {
        bookings.push(at(5, -2_990, "FitHaus Auental", "Mitgliedsbeitrag Fitness"));
    }
    // March: the yearly insurance.
    if month % 12 == 1 {
        bookings.push(at(
            11,
            -31_240,
            "Sicher Versicherung AG",
            "Hausrat Jahresbeitrag",
        ));
    }
    bookings
}

/// What varies from month to month.
fn shopping(month: i16) -> Vec<Booking> {
    let at = |of_month, base, spread, seed, who| {
        let cents = varied(base, spread, month, seed);
        booking(month, of_month, cents, who, "Kartenzahlung")
    };
    vec![
        at(3, -5_240, 3_100, 1, "REWE Markt Auental"),
        at(8, -3_180, 2_400, 2, "EDEKA Sommerfeld"),
        at(12, -2_260, 1_900, 3, "Lidl Auental"),
        at(14, -640, 500, 4, "Backhaus Sonnenkorn"),
        at(17, -4_610, 2_900, 5, "REWE Markt Auental"),
        at(18, -6_350, 1_800, 6, "Aral Tankstelle"),
        at(21, -1_420, 1_700, 7, "dm Drogerie"),
        at(22, -3_850, 2_600, 8, "Trattoria Da Vito"),
    ]
}

/// Mostly what no rule knows.
fn occasional(month: i16) -> Vec<Booking> {
    let at = |of_month, cents, who, what| booking(month, of_month, cents, who, what);
    let mut bookings = Vec::new();
    match month % 6 {
        1 => bookings.push(at(19, -2_500, "Flohmarkt Kasse 7", "Barzahlung Stand")),
        3 => bookings.push(at(19, 6_000, "J. Kowalski", "Anteil Geschenk")),
        5 => bookings.push(at(19, -4_780, "Werkstatt Radschlag", "Rechnung 2291")),
        _ => {}
    }
    // The last three months still wait for review.
    if month >= 15 {
        let cents = varied(-1_850, 900, month, 9);
        bookings.push(at(9, cents, "Hofladen Sonnenfeld", "Kartenzahlung"));
        bookings.push(at(
            25,
            -3_600,
            "Kulturverein Lichtblick",
            "Karten Sommerfest",
        ));
    }
    bookings
}

fn savings_month(month: i16) -> Vec<Booking> {
    let mut bookings = vec![Booking::new(
        day(month, 10),
        40_000,
        "Anna und Ben",
        "Uebertrag Tagesgeld Sparen",
    )];
    if month % 3 == 1 {
        let interest = varied(2_140, 600, month, 10);
        bookings.push(Booking::new(day(month, 28), interest, "DKB", "Zinsen"));
    }
    bookings
}

fn card_month(month: i16) -> Vec<Booking> {
    let at = |of_month: i8, cents, who: &str| Booking::new(day(month, of_month), cents, who, who);
    let mut bookings = vec![
        at(5, -1_399, "Netflix"),
        at(9, varied(-3_890, 4_500, month, 11), "Amazon.de"),
        at(16, varied(-1_240, 2_100, month, 12), "Apotheke am Markt"),
    ];
    match month % 4 {
        0 => bookings.push(at(
            20,
            varied(-7_900, 9_000, month, 13),
            "MediaMarkt Auental",
        )),
        1 => bookings.push(at(23, 2_499, "Amazon.de Erstattung")),
        2 => bookings.push(at(
            24,
            varied(-4_500, 3_000, month, 14),
            "Buchhandlung Seitenweise",
        )),
        _ => bookings.push(at(
            26,
            varied(-18_000, 12_000, month, 15),
            "Reiseportal Fernweh",
        )),
    }
    bookings
}

fn fill_depot(engine: &Engine, folder: &Path, depot: &str) -> Result<(), String> {
    let snapshots = [
        (date(2025, 9, 30), 84, 9_120, 10, 2),
        (date(2025, 12, 30), 96, 9_610, 12, 2),
        (date(2026, 3, 31), 108, 9_240, 12, 2),
        (date(2026, 6, 30), 120, 10_180, 14, 3),
        (date(2026, 7, 15), 124, 10_355, 14, 3),
    ];
    for (day, fund, fund_price, shares, bonds) in snapshots {
        let positions: [Position; 3] = [
            (
                "IE000DEMO001",
                "Welt Aktien ETF (thesaurierend)",
                fund,
                fund_price,
            ),
            (
                "DE000DEMO002",
                "Nordwerk Technik AG",
                shares,
                13_275 + fund_price / 10,
            ),
            ("XS000DEMO003", "Beispielanleihe 2031", bonds, 98_450),
        ];
        let name = format!("Depotuebersicht_{day}.csv");
        import(engine, folder, depot, &name, &depot_export(day, &positions))?;
    }
    Ok(())
}

/// The rows of a counterparty, newest first.
fn rows_of(engine: &Engine, counterparty: &str) -> Result<Vec<TransactionRow>, String> {
    let mut rows = engine.transactions(None).map_err(failed)?;
    rows.retain(|row| row.counterparty.as_deref() == Some(counterparty));
    Ok(rows)
}

/// What the user did by hand: manual corrections and a learned rule.
fn correct(engine: &Engine) -> Result<(), String> {
    for row in rows_of(engine, "J. Kowalski")?.iter().skip(1) {
        engine.apply_to_one(&row.id, "cat-income").map_err(failed)?;
    }
    for row in rows_of(engine, "Werkstatt Radschlag")?.iter().skip(1) {
        engine
            .apply_to_one(&row.id, "cat-mobility")
            .map_err(failed)?;
    }
    let bakery = rows_of(engine, "Backhaus Sonnenkorn")?;
    let newest = bakery.first().ok_or("no bakery booking")?;
    engine
        .apply_and_learn(&newest.id, "cat-groceries", Some("Sonnenkorn"))
        .map_err(failed)
}

/// Two yearly payments are too few to be detected, so the user added the series.
fn add_insurance_series(engine: &Engine) -> Result<(), String> {
    let series = ManualSeriesInput {
        label: "Hausratversicherung".to_owned(),
        category_id: Some("cat-insurance".to_owned()),
        cadence: Cadence::Yearly,
        amount_cents: -31_240,
        next_date: "2027-03-11".parse().map_err(failed)?,
    };
    engine.add_manual_series(&series).map_err(failed)?;
    Ok(())
}
