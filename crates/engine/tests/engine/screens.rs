use jiff::civil::date;
use vault_protocol::{
    AccountType, Bank, Cadence, CalendarDate, CommandError, InputField, ManualSeriesInput,
    NewAccountInput, Period, SeriesOrigin,
};
use vault_store::NewTransaction;

use crate::support::{TestEngine, booking};

fn day(text: &str) -> CalendarDate {
    text.parse().unwrap()
}

/// A Giro account with a monthly rent from January to August and a salary in July.
fn household() -> TestEngine {
    let test = TestEngine::new();
    let account = test.add_account(AccountType::Giro);
    let mut rows: Vec<NewTransaction> = (1..=8)
        .map(|month| NewTransaction {
            booking_date: date(2026, month, 3),
            dedup_hash: format!("rent {month}"),
            ..booking(Some("Hausverwaltung Muster"), "Miete", -90_000)
        })
        .collect();
    rows.push(booking(Some("Arbeitgeber"), "Gehalt", 300_000));
    test.add(&account, &rows);
    test.classify();
    test
}

#[test]
fn an_account_needs_a_name_and_a_supported_type() {
    let test = TestEngine::new();
    let input = |name: &str, bank, account_type| NewAccountInput {
        name: name.to_owned(),
        bank,
        account_type,
        iban: " ".to_owned(),
        owner_ids: Vec::new(),
    };
    let engine = &test.engine;
    let depot = AccountType::Depot;
    let refused = engine.add_account(&input("A", Bank::Dkb, depot));
    assert_eq!(
        refused,
        Err(CommandError::AccountNotSupported {
            bank: Bank::Dkb,
            account_type: depot,
        })
    );
    let field = InputField::Name;
    let refused = engine.add_account(&input(" ", Bank::Ing, depot));
    assert_eq!(refused, Err(CommandError::InvalidInput { field }));

    let id = engine
        .add_account(&input(" Depot ", Bank::Ing, depot))
        .unwrap();
    let overview = engine.overview().unwrap();
    let account = overview.account(&id).unwrap();
    assert_eq!(account.name, "Depot");
    assert_eq!(account.institution.as_deref(), Some("ING"));
    assert_eq!(account.iban, None);
    assert!(account.can_import && !account.live_quotes);
    let offers = vault_engine::account_offers();
    let ing = offers.iter().find(|offer| offer.bank == Bank::Ing);
    assert_eq!(ing.unwrap().account_types, [depot]);
}

#[test]
fn a_profile_filters_the_accounts_and_the_inbox() {
    let test = TestEngine::new();
    let alice = test.engine.add_profile("Alice", None).unwrap();
    let bob = test.engine.add_profile("Bob", Some("#445566")).unwrap();
    let joint = test.giro_with(&["Unbekannt Eins"]);
    let single = test.giro_with(&["Unbekannt Zwei", "Unbekannt Drei"]);
    let engine = &test.engine;
    engine
        .set_account_owners(&joint, &[alice.clone(), bob.clone()])
        .unwrap();
    engine
        .set_account_owners(&single, std::slice::from_ref(&bob))
        .unwrap();
    let overview = engine.overview().unwrap();
    for (profile, count) in [(None, 3), (Some(&alice), 1), (Some(&bob), 3)] {
        let profile = profile.map(String::as_str);
        assert_eq!(overview.review_count(profile), count);
        assert_eq!(engine.review_inbox(profile).unwrap().len(), count);
    }
    engine.delete_profile(&bob).unwrap();
    let overview = engine.overview().unwrap();
    assert_eq!(overview.accounts.len(), 2);
    assert_eq!(overview.review_count(Some(&bob)), 0);
}

#[test]
fn the_dashboard_starts_with_the_latest_month() {
    let test = household();
    let view = test.engine.dashboard(None, None).unwrap();
    let august = day("2026-08-03").calendar_month();
    assert_eq!(view.period, Period::Month(august));
    // No income yet in August, so the salary of July is expected.
    assert!(view.totals.is_income_expected);
    assert_eq!(view.totals.income_cents, 300_000);
    assert_eq!(view.totals.expense_cents, 90_000);
    assert_eq!(view.totals.net_cents, 210_000);
    assert_eq!(view.months.len(), 8);
    assert_eq!(view.years, [2026]);
    assert_eq!(view.cash_flow.months.len(), 8);
    assert_eq!(view.cash_flow.peak_cents, 300_000);
    assert_eq!(view.recurring.len(), 1);
    assert_eq!(view.forecast.fixed_expense_cents, 90_000);
    // The rest of August and six months
    assert_eq!(view.forecast.projection.unwrap().points.len(), 7);
}

#[test]
fn a_slice_leads_to_its_transactions() {
    let test = household();
    let all = test.engine.dashboard(None, Some(Period::AllTime)).unwrap();
    assert_eq!(all.totals.expense_cents, 720_000);
    assert_eq!(all.spending.len(), 1);
    let slice = &all.spending[0];
    let rows = test
        .engine
        .spending_details(None, all.period, &slice.category_ids)
        .unwrap();
    assert_eq!(rows.len(), 8);
    assert_eq!(rows[0].booking_date, day("2026-08-03"));
}

#[test]
fn a_detected_series_can_be_renamed_and_hidden() {
    let test = household();
    let engine = &test.engine;
    let dashboard = || engine.dashboard(None, None).unwrap();
    let SeriesOrigin::Detected {
        merchant_key,
        detected_label,
    } = dashboard().recurring[0].origin.clone()
    else {
        panic!("a manual series");
    };
    engine.rename_series(&merchant_key, " Rent ").unwrap();
    assert_eq!(dashboard().recurring[0].label, "Rent");
    engine.set_series_hidden(&merchant_key, true).unwrap();
    let view = dashboard();
    assert_eq!(view.recurring, []);
    assert_eq!(view.hidden_series[0].label, "Rent");
    // It is not projected by itself any more, so its payments are irregular spending.
    assert_eq!(view.forecast.fixed_expense_cents, 0);
    assert_eq!(view.forecast.irregular.unwrap().expense_cents, 90_000);
    engine.set_series_hidden(&merchant_key, false).unwrap();
    assert_eq!(dashboard().recurring[0].label, "Rent");
    engine.reset_series(&merchant_key).unwrap();
    assert_eq!(dashboard().recurring[0].label, detected_label);
}

#[test]
fn an_own_series_is_projected_too() {
    let test = household();
    let engine = &test.engine;
    let candidates = engine.series_candidates(None).unwrap();
    assert_eq!(candidates.len(), 1);
    assert_eq!(candidates[0].label, "Arbeitgeber");
    let mut input = ManualSeriesInput {
        label: "Salary".to_owned(),
        category_id: candidates[0].category_id.clone(),
        cadence: Cadence::Monthly,
        amount_cents: candidates[0].amount_cents,
        next_date: day("2026-09-01"),
    };
    let id = engine.add_manual_series(&input).unwrap();
    let forecast = || engine.dashboard(None, None).unwrap().forecast;
    assert_eq!(forecast().fixed_income_cents, 300_000);
    input.amount_cents = 310_000;
    engine.update_manual_series(&id, &input).unwrap();
    assert_eq!(forecast().fixed_income_cents, 310_000);
    engine.delete_manual_series(&id).unwrap();
    assert_eq!(forecast().fixed_income_cents, 0);
}

#[test]
fn an_export_has_the_rows_in_the_order_shown() {
    let test = TestEngine::new();
    test.giro_with(&["REWE Müller", "Zoo"]);
    test.classify();
    let path = test.file("export.csv");
    let ids = ["Zoo", "REWE"].map(|text| test.find(text).id);
    let columns = ["a", "b", "c", "d", "e", "f", "g", "h"].map(str::to_owned);
    test.engine
        .export_transactions(&path, &ids, &columns)
        .unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    let mut lines = text.split("\r\n");
    assert_eq!(lines.next(), Some("\u{feff}a;b;c;d;e;f;g;h"));
    assert!(lines.next().unwrap().starts_with("01.07.2026;;GIRO;Zoo;"));
    assert_eq!(
        lines.next(),
        Some("01.07.2026;;GIRO;REWE Müller;purpose;Umsatz;-11,60;Lebensmittel")
    );

    let folder = test.file("missing/export.csv");
    let failed = test.engine.export_transactions(&folder, &ids, &columns);
    assert!(matches!(failed, Err(CommandError::FileNotWritten { .. })));
}
