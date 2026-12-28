//! The dashboard: cards, charts, recurring series and forecast.

use super::{Language, text};
use crate::format;
use vault_protocol::{Cadence, Period};

// Stat cards
text!(net_worth, "Net worth", "Vermögen");
text!(income, "Income", "Einnahmen");
text!(expense, "Expense", "Ausgaben");
text!(net, "Net", "Netto");
text!(total, "Total", "Gesamt");
text!(all_time, "All time", "Gesamter Zeitraum");
text!(est_tag, "≈ EST", "≈ CA.");

// Period selector
text!(
    last_months(n: usize),
    "Last {n} months",
    "Letzte {n} Monate"
);
text!(year_to_date, "Year to date", "Laufendes Jahr");
text!(custom_range, "Custom range…", "Eigener Zeitraum…");
text!(custom_range_title, "Custom date range", "Eigener Zeitraum");
text!(
    custom_range_hint,
    "Leave a field empty for an open end.",
    "Leer lassen für ein offenes Ende."
);
text!(from_date_label, "From (YYYY-MM-DD)", "Von (JJJJ-MM-TT)");
text!(to_date_label, "To (YYYY-MM-DD)", "Bis (JJJJ-MM-TT)");
text!(
    range_between(from: &str, to: &str),
    "{from} – {to}",
    "{from} – {to}"
);
text!(range_from(from: &str), "from {from}", "ab {from}");
text!(range_until(to: &str), "until {to}", "bis {to}");

/// What the period-dependent panels of the dashboard cover.
pub(crate) fn period_label(language: Language, period: Period) -> String {
    match period {
        Period::AllTime => all_time(language).to_owned(),
        Period::Last3Months => last_months(language, 3),
        Period::Last6Months => last_months(language, 6),
        Period::Last12Months => last_months(language, 12),
        Period::YearToDate => year_to_date(language).to_owned(),
        Period::Year(year) => year.to_string(),
        Period::Month(month) => format::month(language, month),
        Period::Custom { from, to } => match (from.map(format::date), to.map(format::date)) {
            (Some(from), Some(to)) => range_between(language, &from, &to),
            (Some(from), None) => range_from(language, &from),
            (None, Some(to)) => range_until(language, &to),
            (None, None) => all_time(language).to_owned(),
        },
    }
}

// Cards
text!(
    spending_by_category(period: &str),
    "Spending by category · {period}",
    "Ausgaben nach Kategorie · {period}"
);
text!(no_spending_yet, "No spending yet.", "Noch keine Ausgaben.");
text!(
    monthly_cash_flow,
    "Monthly cash flow",
    "Monatlicher Cashflow"
);
text!(
    trailing_window_note,
    "Last 12 months · not affected by the period",
    "Letzte 12 Monate · unabhängig vom Zeitraum"
);
text!(
    forecast_window_note,
    "From the last 12 months · not affected by the period",
    "Aus den letzten 12 Monaten · unabhängig vom Zeitraum"
);
text!(
    no_transactions_yet_import,
    "No transactions yet. Import a statement.",
    "Noch keine Umsätze. Importiere einen Auszug."
);
text!(net_trend, "Net trend", "Netto-Trend");
text!(recurring, "Recurring", "Wiederkehrend");
text!(tap_to_edit, "tap to edit", "zum Bearbeiten tippen");
text!(hidden_count(n: usize), "{n} hidden", "{n} ausgeblendet");
text!(
    no_recurring_yet,
    "No recurring transactions detected yet — add one with “+ Add”.",
    "Noch keine wiederkehrenden Umsätze erkannt — füge eins mit „+ Neu“ hinzu."
);
text!(manual_badge, "manual", "manuell");
text!(next_occurrence(date: &str), "next {date}", "nächste {date}");
text!(
    ended_last_seen(month: &str),
    "ended · last seen {month}",
    "beendet · zuletzt {month}"
);
pub(crate) fn ended_excluded_note(language: Language, n: usize) -> String {
    match (language, n) {
        (Language::En, 1) => {
            "1 series has ended (dimmed) and is left out of the forecast.".to_owned()
        }
        (Language::En, _) => {
            format!("{n} series have ended (dimmed) and are left out of the forecast.")
        }
        (Language::De, 1) => {
            "1 Serie ist beendet (ausgegraut) und fließt nicht in die Prognose ein.".to_owned()
        }
        (Language::De, _) => {
            format!("{n} Serien sind beendet (ausgegraut) und fließen nicht in die Prognose ein.")
        }
    }
}
text!(
    ended_explanation(month: &str),
    "No occurrence since {month}, well past its due date — treated as ended and excluded from the forecast. It comes back on its own if it is paid again; hide it to remove it for good, or add it by hand to keep projecting it.",
    "Seit {month} keine Buchung mehr, deutlich über den fälligen Termin hinaus — gilt als beendet und fließt nicht in die Prognose ein. Sie kehrt von selbst zurück, sobald wieder gezahlt wird; zum endgültigen Entfernen ausblenden oder von Hand hinzufügen, um sie weiter einzurechnen."
);
text!(
    amount_changed(previous: &str, current: &str, since: &str),
    "{previous} → {current} since {since}",
    "{previous} → {current} seit {since}"
);
text!(show_less, "Show less", "Weniger anzeigen");
text!(show_all(n: usize), "Show all {n}", "Alle {n} anzeigen");
text!(
    forecast_title,
    "Forecast · next 6 months",
    "Prognose · nächste 6 Monate"
);
text!(
    fixed_summary(income: &str, expense: &str, net: &str),
    "Fixed income {income} · fixed costs {expense} · free {net} / month",
    "Feste Einnahmen {income} · feste Kosten {expense} · frei {net} / Monat"
);
text!(
    variable_summary(mean: &str, std_dev: &str, months: usize),
    "Variable spending ø {mean} ± {std_dev} / month (last {months} mo)",
    "Variable Ausgaben ø {mean} ± {std_dev} / Monat (letzte {months} Mon.)"
);
text!(
    not_enough_forecast,
    "Not enough recurring data to forecast yet.",
    "Noch nicht genug wiederkehrende Daten für eine Prognose."
);
text!(now_label, "now", "jetzt");
text!(
    projected_balance_label,
    "Projected balance (± 1σ variable spend)",
    "Prognostizierter Saldo (± 1σ variable Ausgaben)"
);
text!(
    projected_approx(balance: &str, by_label: &str, delta_signed: &str),
    "≈ {balance} by {by_label} · {delta_signed} over 6 months",
    "≈ {balance} bis {by_label} · {delta_signed} über 6 Monate"
);
text!(
    projected_range(low: &str, high: &str),
    "range {low} … {high}",
    "Spanne {low} … {high}"
);
text!(
    shortfall_warning,
    "⚠ Could go negative within the range — possible cash shortfall.",
    "⚠ Könnte im Zeitraum negativ werden — möglicher Liquiditätsengpass."
);

// Spending donut & drill-down
text!(
    other_categories(n: usize),
    "Other ({n} categories)",
    "Weitere ({n} Kategorien)"
);
text!(
    click_category_hint,
    "click a category for details",
    "Kategorie für Details anklicken"
);
text!(
    category_detail_subtitle(period: &str, count: usize),
    "{period} · {count} transactions",
    "{period} · {count} Umsätze"
);
text!(
    no_transactions_in_period,
    "No transactions in this period.",
    "Keine Umsätze in diesem Zeitraum."
);
text!(unknown_counterparty, "Unknown", "Unbekannt");

// Recurring dialogs
text!(
    recurring_series_title,
    "Recurring series",
    "Wiederkehrende Serie"
);
text!(
    detected_as(label: &str, cadence: &str, amount: &str),
    "Detected as \"{label}\" · {cadence} · {amount}",
    "Erkannt als „{label}“ · {cadence} · {amount}"
);
text!(
    hide_from_recurring,
    "Hide from recurring",
    "Aus Wiederkehrend ausblenden"
);
text!(
    hidden_recurring_title,
    "Hidden recurring series",
    "Ausgeblendete wiederkehrende Serien"
);
text!(nothing_hidden, "Nothing hidden.", "Nichts ausgeblendet.");
text!(unhide, "Unhide", "Einblenden");
text!(
    add_recurring_pick_title,
    "Add recurring · pick a transaction",
    "Wiederkehrend hinzufügen · Umsatz auswählen"
);
text!(
    search_counterparty,
    "Search counterparty",
    "Zahlungspartner suchen"
);
text!(
    no_matching_transactions,
    "No matching transactions to base a series on.",
    "Keine passenden Umsätze als Grundlage für eine Serie."
);
text!(
    candidate_subtitle(count: usize, last_date: &str),
    "{count}× · last {last_date}",
    "{count}× · zuletzt {last_date}"
);
text!(
    add_recurring_series_title,
    "Add recurring series",
    "Wiederkehrende Serie hinzufügen"
);
text!(
    edit_recurring_series_title,
    "Edit recurring series",
    "Wiederkehrende Serie bearbeiten"
);
text!(
    amount_from_transaction,
    "Amount (from the selected transaction)",
    "Betrag (aus dem ausgewählten Umsatz)"
);
text!(
    next_date_label,
    "Next date (YYYY-MM-DD)",
    "Nächstes Datum (JJJJ-MM-TT)"
);
text!(category_prefix, "Category", "Kategorie");
pub(crate) fn cadence_label(language: Language, cadence: Cadence) -> &'static str {
    match cadence {
        Cadence::Monthly => language.pick("Monthly", "Monatlich"),
        Cadence::Quarterly => language.pick("Quarterly", "Vierteljährlich"),
        Cadence::Yearly => language.pick("Yearly", "Jährlich"),
    }
}

// Charts
text!(
    expected_range(low: &str, high: &str),
    "exp. {low} … {high}",
    "erw. {low} … {high}"
);
