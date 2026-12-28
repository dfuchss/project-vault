//! The list of recurring series.

use super::series_dialog::{SeriesDialog, SeriesDialogs};
use super::{PanelHead, money_class};
use crate::components::button::{Button, ButtonKind};
use crate::components::card::Card;
use crate::components::chip::{Badge, Chip};
use crate::format;
use crate::i18n::{Language, common, dashboard as texts, use_language};
use crate::state::localized;
use crate::vault_data::VaultData;
use leptos::prelude::*;
use std::collections::HashMap;
use vault_protocol::{AmountChange, SeriesOrigin, SeriesView};

/// How many series show before "Show all".
const SHORT_LIST: usize = 12;

#[component]
pub(super) fn RecurringCard(
    series: Memo<Vec<SeriesView>>,
    hidden: Memo<Vec<SeriesView>>,
) -> impl IntoView {
    let language = use_language();
    let dialog = RwSignal::new(None);
    let hidden_count = Memo::new(move |_| hidden.with(Vec::len));
    let is_empty = Memo::new(move |_| series.with(Vec::is_empty));
    view! {
        <Card>
            <PanelHead title=Signal::derive(move || texts::recurring(language.get()).to_owned())>
                <Show when=move || !is_empty.get()>
                    <span>{localized(texts::tap_to_edit)}</span>
                </Show>
                <Show when=move || hidden_count.get() != 0>
                    <Button
                        kind=ButtonKind::Quiet
                        on_click=move || dialog.set(Some(SeriesDialog::Hidden))
                    >
                        {move || texts::hidden_count(language.get(), hidden_count.get())}
                    </Button>
                </Show>
                <Button
                    kind=ButtonKind::Quiet
                    on_click=move || dialog.set(Some(SeriesDialog::PickCandidate))
                >
                    {localized(common::add_short)}
                </Button>
            </PanelHead>
            <Show
                when=move || !is_empty.get()
                fallback=|| view! { <p class="secondary">{localized(texts::no_recurring_yet)}</p> }
            >
                <SeriesList series dialog />
            </Show>
        </Card>
        <SeriesDialogs dialog hidden />
    }
}

#[component]
fn SeriesList(
    series: Memo<Vec<SeriesView>>,
    dialog: RwSignal<Option<SeriesDialog>>,
) -> impl IntoView {
    let language = use_language();
    let shows_all = RwSignal::new(false);
    let count = Memo::new(move |_| series.with(Vec::len));
    let ended = Memo::new(move |_| {
        series.with(|series| series.iter().filter(|series| !series.is_active).count())
    });
    // By key, so that a row keeps its element, and with it the focus, when its series changes.
    let by_key = Memo::new(move |_| series.with(|series| keyed(series)));
    let shown = move || {
        let most = if shows_all.get() {
            usize::MAX
        } else {
            SHORT_LIST
        };
        by_key.with(|series| {
            series
                .iter()
                .take(most)
                .map(|(key, _)| key.clone())
                .collect::<Vec<_>>()
        })
    };
    let row = move |key: String| {
        let find = move |series: &Vec<(String, SeriesView)>| {
            series
                .iter()
                .find(|(other, _)| *other == key)
                .map(|(_, series)| series.clone())
        };
        let series = Memo::new(move |_| by_key.with(&find));
        view! {
            <li>
                <button
                    type="button"
                    class="series-row"
                    class:ended=move || {
                        series.with(|series| series.as_ref().is_some_and(|series| !series.is_active))
                    }
                    on:click=move |_| dialog.set(series.get_untracked().map(SeriesDialog::Edit))
                >
                    {move || series.get().map(|series| view! { <SeriesContent series /> })}
                </button>
            </li>
        }
    };
    view! {
        <ul class="series-list">
            <For each=shown key=String::clone children=row />
        </ul>
        <Show when=move || ended.get() != 0>
            <p class="secondary">{move || texts::ended_excluded_note(language.get(), ended.get())}</p>
        </Show>
        <Show when=move || { count.get() > SHORT_LIST }>
            <Button
                kind=ButtonKind::Quiet
                on_click=move || shows_all.update(|shows_all| *shows_all = !*shows_all)
            >
                {move || {
                    if shows_all.get() {
                        texts::show_less(language.get()).to_owned()
                    } else {
                        texts::show_all(language.get(), count.get())
                    }
                }}
            </Button>
        </Show>
    }
}

/// The series with keys that stay the same when they change. A payer may have several, such as a
/// salary and a bonus, which are told apart by their order.
fn keyed(series: &[SeriesView]) -> Vec<(String, SeriesView)> {
    let mut seen: HashMap<&str, usize> = HashMap::new();
    series
        .iter()
        .map(|series| {
            let (kind, id) = match &series.origin {
                SeriesOrigin::Detected { merchant_key, .. } => ("detected", merchant_key),
                SeriesOrigin::Manual { id } => ("manual", id),
            };
            let count = seen.entry(id).or_default();
            *count += 1;
            (format!("{kind} {count} {id}"), series.clone())
        })
        .collect()
}

/// What a series is, when it is due and what it costs.
#[component]
pub(super) fn SeriesContent(series: SeriesView) -> impl IntoView {
    let vault = expect_context::<VaultData>();
    let language = use_language();
    let category = series.category_id.and_then(|id| {
        vault.overview.with(|overview| {
            let category = overview.as_ref()?.category(&id)?;
            let color = category
                .color
                .clone()
                .unwrap_or_else(|| "var(--outline)".to_owned());
            let name = category.name.clone();
            Some(view! { <Chip color=color>{name}</Chip> })
        })
    });
    let (is_active, next, last) = (series.is_active, series.next_date, series.last_date);
    let due = move || {
        let language = language.get();
        if is_active {
            texts::next_occurrence(language, &format::date(next))
        } else {
            texts::ended_last_seen(language, &format::month(language, last.calendar_month()))
        }
    };
    let is_manual = matches!(series.origin, SeriesOrigin::Manual { .. });
    view! {
        <span class="series-text">
            <span class="ellipsis series-name">{series.label}</span>
            <span class="series-facts">
                <Badge>{move || texts::cadence_label(language.get(), series.cadence)}</Badge>
                {is_manual.then(|| view! { <Badge>{localized(texts::manual_badge)}</Badge> })}
                {category}
                <span class="secondary">{due}</span>
            </span>
            {series
                .amount_change
                .map(|change| {
                    view! {
                        <span class="secondary tabular">
                            {move || change_text(language.get(), change)}
                        </span>
                    }
                })}
        </span>
        <span class=format!(
            "amount {}",
            money_class(series.amount_cents),
        )>{format::money(series.amount_cents)}</span>
    }
}

/// "850,00 € → 910,00 € since March 2026".
pub(super) fn change_text(language: Language, change: AmountChange) -> String {
    texts::amount_changed(
        language,
        &format::money(change.previous_cents),
        &format::money(change.current_cents),
        &format::month(language, change.since.calendar_month()),
    )
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use vault_protocol::{Cadence, CalendarDate};

    pub(in crate::screens::dashboard) fn series(origin: SeriesOrigin) -> SeriesView {
        SeriesView {
            origin,
            label: "Miete".to_owned(),
            category_id: None,
            cadence: Cadence::Monthly,
            amount_cents: -91_000,
            next_date: CalendarDate::new(2026, 8, 1).unwrap(),
            last_date: CalendarDate::new(2026, 7, 1).unwrap(),
            is_active: true,
            amount_change: None,
        }
    }

    #[test]
    fn two_series_of_one_payer_have_different_keys() {
        let detected = || {
            series(SeriesOrigin::Detected {
                merchant_key: "ARBEITGEBER".to_owned(),
                detected_label: "Arbeitgeber".to_owned(),
            })
        };
        let manual = series(SeriesOrigin::Manual { id: "1".to_owned() });
        let keyed = keyed(&[detected(), manual, detected()]);
        let keys: Vec<_> = keyed.iter().map(|(key, _)| key.as_str()).collect();
        assert_eq!(
            keys,
            [
                "detected 1 ARBEITGEBER",
                "manual 1 1",
                "detected 2 ARBEITGEBER"
            ]
        );
    }

    #[test]
    fn a_change_names_both_amounts_and_the_month() {
        let change = AmountChange {
            previous_cents: -85_000,
            current_cents: -91_000,
            since: CalendarDate::new(2026, 3, 1).unwrap(),
        };
        assert_eq!(
            change_text(Language::En, change),
            "-850,00\u{a0}€ → -910,00\u{a0}€ since March 2026"
        );
    }
}
