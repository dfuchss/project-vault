//! The holdings of a Depot on the day of a snapshot, and their live prices.

use super::labels::german_decimal;
use super::{AccountData, Requests};
use crate::api;
use crate::components::button::{Button, ButtonKind, IconButton};
use crate::components::confirm::ConfirmDialog;
use crate::components::icon::Icon;
use crate::components::select::{Choice, SelectPill};
use crate::components::submission::Submission;
use crate::format::{self, LocalTime};
use crate::i18n::account_detail as texts;
use crate::i18n::{Language, use_language};
use crate::state::{Shell, localized};
use crate::vault_data::VaultData;
use leptos::prelude::*;
use leptos::task::spawn_local;
use vault_protocol::{
    CalendarDate, DepotSnapshot, DepotView, HoldingView, QuoteRefresh, SnapshotEntry,
};

/// The snapshot on screen.
#[derive(Clone, Copy)]
struct ShownSnapshot {
    /// The day the user picked; None follows the newest snapshot.
    picked: RwSignal<Option<CalendarDate>>,
    /// The one before stays until the picked one has arrived.
    snapshot: RwSignal<Option<DepotSnapshot>>,
}

impl ShownSnapshot {
    fn new(account: AccountData) -> Self {
        let shown = Self {
            picked: RwSignal::new(None),
            snapshot: RwSignal::new(None),
        };
        let shell = expect_context::<Shell>();
        let requests = Requests::new();
        Effect::new(move |_| {
            let picked = shown.picked.get();
            let request = requests.next();
            let newest = account
                .depot
                .with(|depot| newest_unless(depot.as_ref(), picked));
            let Err(date) = newest else {
                shown.snapshot.set(newest.unwrap_or_default());
                return;
            };
            let account_id = account.id.get_value();
            spawn_local(async move {
                let result = api::depot_snapshot(&account_id, date).await;
                if !requests.is_latest(request) {
                    return;
                }
                if let Some(snapshot) = shell.report(result) {
                    shown.snapshot.set(Some(snapshot));
                }
            });
        });
        shown
    }
}

/// The newest snapshot, or `Err` with the day to fetch if `picked` is another one. A picked day
/// can be gone, after its import was taken back.
fn newest_unless(
    depot: Option<&DepotView>,
    picked: Option<CalendarDate>,
) -> Result<Option<DepotSnapshot>, CalendarDate> {
    let Some(DepotView { snapshots, newest }) = depot else {
        return Ok(None);
    };
    let is_other = |date: &CalendarDate| {
        newest.as_ref().is_none_or(|newest| newest.date != *date)
            && snapshots.iter().any(|entry| entry.date == *date)
    };
    match picked.filter(is_other) {
        Some(date) => Err(date),
        None => Ok(newest.clone()),
    }
}

#[component]
pub(super) fn DepotPane(account: AccountData) -> impl IntoView {
    let shown = ShownSnapshot::new(account);
    let total = move || {
        let cents = shown
            .snapshot
            .with(|snapshot| Some(snapshot.as_ref()?.total_cents));
        cents.map(format::money)
    };
    view! {
        <section class="depot card">
            <div class="depot-head">
                <h2>{localized(texts::holdings)}</h2>
                <SnapshotPicker account shown />
                <LivePrices account picked=shown.picked />
                <span class="depot-total">
                    <span class="secondary">{localized(texts::total)}</span>
                    <span class="depot-amount tabular">{total}</span>
                </span>
            </div>
            <HoldingsTable account shown />
        </section>
    }
}

#[component]
fn SnapshotPicker(account: AccountData, shown: ShownSnapshot) -> impl IntoView {
    let language = use_language();
    let choices = Memo::new(move |_| {
        account.depot.with(|depot| {
            let snapshots = depot.iter().flat_map(|depot| &depot.snapshots);
            snapshots
                .map(|&SnapshotEntry { date, is_live }| {
                    let day = format::date(date);
                    let label = if is_live {
                        texts::live_snapshot_label(language.get(), &day)
                    } else {
                        day
                    };
                    Choice::new(date, label)
                })
                .collect::<Vec<_>>()
        })
    });
    let current = move || {
        shown
            .snapshot
            .with(|snapshot| snapshot.as_ref().map(|snapshot| snapshot.date))
    };
    view! {
        <SelectPill
            label=localized(texts::snapshot_prefix)
            choices
            value=Signal::derive(current)
            on_select=move |date| shown.picked.set(Some(date))
        />
    }
}

/// Fetches prices, only when the user asks for it. The first time, they have to allow it.
#[component]
fn LivePrices(account: AccountData, picked: RwSignal<Option<CalendarDate>>) -> impl IntoView {
    let data = expect_context::<VaultData>();
    let shell = expect_context::<Shell>();
    let language = use_language();
    let asking = RwSignal::new(false);
    let fetching = RwSignal::new(false);
    let is_allowed = Memo::new(move |_| {
        account
            .summary
            .with(|account| account.as_ref().is_some_and(|account| account.live_quotes))
    });
    let refresh = move || {
        fetching.set(true);
        let account_id = account.id.get_value();
        spawn_local(async move {
            let result = api::refresh_quotes(&account_id).await;
            fetching.set(false);
            if let Some(outcome) = shell.report(result) {
                announce(shell, outcome);
                picked.set(None);
            }
            data.changed();
        });
    };
    let turn_off = move || {
        let account_id = account.id.get_value();
        spawn_local(async move {
            shell.report(api::set_live_quotes(&account_id, false).await);
            data.changed();
        });
    };
    let allow = move |submission: Submission| {
        let account_id = account.id.get_value();
        let call = async move { api::set_live_quotes(&account_id, true).await };
        submission.run(call, move |()| {
            asking.set(false);
            refresh();
        });
    };
    let button_text = move || {
        if fetching.get() {
            texts::fetching_quotes(language.get())
        } else {
            texts::refresh_prices(language.get())
        }
    };
    let press = move || {
        if is_allowed.get_untracked() {
            refresh();
        } else {
            asking.set(true);
        }
    };
    view! {
        <div class="live-prices" class:fetching=fetching>
            <Button disabled=fetching on_click=press>
                <Icon icon=icondata::LuRefreshCw />
                {button_text}
            </Button>
            <span class="visually-hidden" role="status">
                {move || fetching.get().then(|| texts::fetching_quotes(language.get()))}
            </span>
            <Show when=move || is_allowed.get()>
                <IconButton
                    icon=icondata::LuCloudOff
                    label=localized(texts::disable_live_quotes)
                    disabled=fetching
                    on_click=turn_off
                />
            </Show>
        </div>
        <ConfirmDialog
            open=asking
            on_close=move |()| asking.set(false)
            title=localized(texts::enable_live_quotes_title)
            body=localized(texts::enable_live_quotes_body)
            confirm=localized(texts::enable_live_quotes_confirm)
            kind=ButtonKind::Primary
            on_confirm=allow
        />
    }
}

fn announce(shell: Shell, outcome: QuoteRefresh) {
    let language = shell.settings.with_untracked(|settings| settings.language);
    let explanation: fn(Language) -> &'static str = match outcome {
        QuoteRefresh::Refreshed {
            repriced,
            carried,
            total_cents,
        } => {
            let total = format::money(total_cents);
            let text = texts::quotes_refreshed(language, repriced, carried, &total);
            shell.toasts.success(text);
            return;
        }
        QuoteRefresh::NoStatement => texts::quotes_no_statement,
        QuoteRefresh::StatementToday => texts::quotes_statement_today,
        QuoteRefresh::Unavailable | QuoteRefresh::NoQuotes => texts::quotes_unavailable,
        QuoteRefresh::Superseded => texts::quotes_superseded,
    };
    shell.toasts.info(explanation(language));
}

#[component]
fn HoldingsTable(account: AccountData, shown: ShownSnapshot) -> impl IntoView {
    // In a live snapshot, a position without a quote was carried over from the statement.
    let is_live = move |date: CalendarDate| {
        account.depot.with_untracked(|depot| {
            let mut snapshots = depot.iter().flat_map(|depot| &depot.snapshots);
            snapshots.any(|entry| entry.date == date && entry.is_live)
        })
    };
    let rows = move || {
        shown.snapshot.get().map(|snapshot| {
            let is_live = is_live(snapshot.date);
            let holdings = snapshot.holdings.into_iter();
            holdings
                .map(|holding| view! { <HoldingRow holding is_live /> })
                .collect_view()
        })
    };
    view! {
        <div class="holdings" role="region" tabindex="0" aria-label=localized(texts::holdings)>
            <table>
                <thead>
                    <tr>
                        <th scope="col">{localized(texts::security_column)}</th>
                        <th scope="col">{localized(texts::quantity_column)}</th>
                        <th scope="col">{localized(texts::price_column)}</th>
                        <th scope="col">{localized(texts::value_column)}</th>
                    </tr>
                </thead>
                <tbody>{rows}</tbody>
            </table>
        </div>
    }
}

#[component]
fn HoldingRow(holding: HoldingView, is_live: bool) -> impl IntoView {
    let codes = [holding.isin, holding.wkn];
    let codes: Vec<String> = codes.into_iter().flatten().collect();
    let price = holding.price.map(|price| match german_decimal(&price, 2) {
        // Live prices are stored without their currency, which is always the euro.
        number if number.ends_with(|last: char| last.is_ascii_digit()) => format!("{number} EUR"),
        text => text,
    });
    let quoted = holding
        .quoted_at
        .and_then(LocalTime::from_millis)
        .zip(LocalTime::now())
        .map(|(moment, now)| format::quote_time(moment, now));
    let origin = match quoted {
        Some(time) => Some(view! { <span class="quote-time">{time}</span> }.into_any()),
        None if is_live => Some(
            view! { <span class="quote-carried">{localized(texts::from_the_statement)}</span> }
                .into_any(),
        ),
        None => None,
    };
    view! {
        <tr>
            <th scope="row">
                <span class="holding-name">{holding.name}</span>
                <span class="holding-codes">{codes.join(" · ")}</span>
            </th>
            <td>{german_decimal(&holding.quantity, 0)}</td>
            <td>{price.unwrap_or_else(|| "—".to_owned())} {origin}</td>
            <td class="holding-value">{format::money(holding.market_value_cents)}</td>
        </tr>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picked_day_is_fetched_unless_it_is_the_newest_or_gone() {
        let day = |text: &str| text.parse::<CalendarDate>().unwrap();
        let (june, july) = (day("2026-06-30"), day("2026-07-31"));
        let newest = DepotSnapshot {
            date: july,
            total_cents: 0,
            holdings: Vec::new(),
        };
        let entry = |date| SnapshotEntry {
            date,
            is_live: false,
        };
        let depot = DepotView {
            snapshots: vec![entry(july), entry(june)],
            newest: Some(newest.clone()),
        };
        let shown = |picked| newest_unless(Some(&depot), picked);
        assert_eq!(shown(None), Ok(Some(newest.clone())));
        assert_eq!(shown(Some(july)), Ok(Some(newest.clone())));
        assert_eq!(shown(Some(june)), Err(june));
        assert_eq!(shown(Some(day("2025-01-01"))), Ok(Some(newest)));
        assert_eq!(newest_unless(None, Some(june)), Ok(None));
    }
}
