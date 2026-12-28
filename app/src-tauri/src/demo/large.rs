//! The household with 20,000 more bookings over five years, to see how the app copes.

use std::path::Path;

use jiff::{ToSpan, civil::date};
use vault_engine::Engine;
use vault_protocol::AccountType;

use super::{
    failed, household, import,
    statements::{Booking, account_export, card_export},
};

/// Merchants the rules know and, at the end, some they do not.
const MERCHANTS: [&str; 16] = [
    "REWE Markt",
    "EDEKA Center",
    "Lidl Filiale",
    "ALDI SUED",
    "dm Drogerie",
    "Rossmann",
    "Aral Tankstelle",
    "Shell Station",
    "Amazon.de",
    "MediaMarkt",
    "Trattoria Da Vito",
    "Deutsche Bahn",
    "Apotheke am Markt",
    "Kiosk Morgenrot",
    "Atelier Blaupause",
    "Hofladen Sonnenfeld",
];
const DAYS: i64 = 5 * 365;

pub(super) fn fill(engine: &Engine, folder: &Path) -> Result<(), String> {
    household::fill(engine, folder)?;
    let overview = engine.overview().map_err(failed)?;
    for (account_type, count) in [
        (AccountType::Giro, 15_000),
        (AccountType::Kreditkarte, 5_000),
    ] {
        let account = overview
            .accounts
            .iter()
            .find(|account| account.account_type == account_type)
            .ok_or("no account")?;
        let bookings = bookings(count, account_type)?;
        let last_day = date(2026, 7, 30);
        let balance = account.balance_cents.unwrap_or_default();
        let text = if account_type == AccountType::Giro {
            account_export("Girokonto", last_day, balance, &bookings)
        } else {
            card_export(last_day, balance, &bookings)
        };
        let name = format!("Archiv_{account_type:?}.csv");
        import(engine, folder, &account.id, &name, &text)?;
    }
    Ok(())
}

/// `count` debits, evenly over the days up to the end of July 2026.
fn bookings(count: i64, account_type: AccountType) -> Result<Vec<Booking>, String> {
    (0..count)
        .map(|index| {
            let day = date(2026, 7, 30)
                .checked_sub((index * DAYS / count).days())
                .map_err(failed)?;
            let merchant = MERCHANTS[usize::try_from(index * 7 % 16).map_err(failed)?];
            let cents = -(300 + index * 7919 % 9_000);
            let purpose = format!("Kartenzahlung {account_type:?} {index:05}");
            Ok(Booking::new(day, cents, merchant, &purpose))
        })
        .collect()
}
