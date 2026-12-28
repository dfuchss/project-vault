//! The dialogs of the recurring series: changing a detected one, the hidden ones, and the way to
//! an own one.

use super::manual_series::{CandidatePicker, ManualSeriesForm, SeriesDraft};
use super::recurring::{SeriesContent, change_text};
use crate::api;
use crate::components::button::{Button, ButtonKind};
use crate::components::dialog::{DialogActions, Modal};
use crate::components::fields::TextInput;
use crate::components::submission::{DialogForm, Submission, SubmissionError};
use crate::format;
use crate::i18n::{Language, common, dashboard as texts, use_language};
use crate::state::localized;
use crate::vault_data::VaultData;
use leptos::prelude::*;
use vault_protocol::{SeriesOrigin, SeriesView};

/// Which dialog is open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum SeriesDialog {
    Edit(SeriesView),
    /// The first step of an own series: which counterparty.
    PickCandidate,
    /// The second step.
    Add(SeriesDraft),
    Hidden,
}

impl SeriesDialog {
    fn title(&self, language: Language) -> &'static str {
        match self {
            Self::Edit(series) if matches!(series.origin, SeriesOrigin::Manual { .. }) => {
                texts::edit_recurring_series_title(language)
            }
            Self::Edit(_) => texts::recurring_series_title(language),
            Self::PickCandidate => texts::add_recurring_pick_title(language),
            Self::Add(_) => texts::add_recurring_series_title(language),
            Self::Hidden => texts::hidden_recurring_title(language),
        }
    }
}

#[component]
pub(super) fn SeriesDialogs(
    dialog: RwSignal<Option<SeriesDialog>>,
    hidden: Memo<Vec<SeriesView>>,
) -> impl IntoView {
    let language = use_language();
    let title = move || {
        dialog.with(|dialog| {
            dialog
                .as_ref()
                .map_or("", |dialog| dialog.title(language.get()))
        })
    };
    let content = move || {
        Some(match dialog.get()? {
            SeriesDialog::Edit(series) => match series.origin.clone() {
                SeriesOrigin::Detected {
                    merchant_key,
                    detected_label,
                } => view! { <DetectedSeries dialog series merchant_key detected_label /> }
                    .into_any(),
                SeriesOrigin::Manual { id } => {
                    let draft = SeriesDraft::of_series(series);
                    view! { <ManualSeriesForm dialog draft id=Some(id) /> }.into_any()
                }
            },
            SeriesDialog::PickCandidate => view! { <CandidatePicker dialog /> }.into_any(),
            SeriesDialog::Add(draft) => {
                view! { <ManualSeriesForm dialog draft id=None /> }.into_any()
            }
            SeriesDialog::Hidden => view! { <HiddenSeries dialog hidden /> }.into_any(),
        })
    };
    view! {
        <Modal
            open=Signal::derive(move || dialog.with(Option::is_some))
            on_close=move || dialog.set(None)
            title
        >
            {content}
        </Modal>
    }
}

/// Renames, hides or resets a detected series.
#[component]
fn DetectedSeries(
    dialog: RwSignal<Option<SeriesDialog>>,
    series: SeriesView,
    merchant_key: String,
    detected_label: String,
) -> impl IntoView {
    let vault = expect_context::<VaultData>();
    let submission = Submission::new();
    let name = RwSignal::new(series.label.clone());
    let is_renamed = series.label != detected_label;
    let key = StoredValue::new(merchant_key);
    let close = move || dialog.set(None);
    let done = move |()| {
        dialog.set(None);
        vault.changed();
    };
    let save = move || {
        let label = name.get_untracked();
        submission.run(
            async move { api::rename_series(&key.get_value(), &label).await },
            done,
        );
    };
    let hide = move || {
        let call = async move { api::set_series_hidden(&key.get_value(), true).await };
        submission.run(call, done);
    };
    let reset = move || {
        submission.run(
            async move { api::reset_series(&key.get_value()).await },
            done,
        );
    };
    view! {
        <DialogForm on_submit=save>
            <Findings series detected_label />
            <TextInput label=localized(common::name) value=name />
            <SubmissionError submission />
            <DialogActions>
                <Button kind=ButtonKind::Danger disabled=submission.busy on_click=hide>
                    {localized(texts::hide_from_recurring)}
                </Button>
                {is_renamed
                    .then(|| {
                        view! {
                            <Button disabled=submission.busy on_click=reset>
                                {localized(common::reset)}
                            </Button>
                        }
                    })}
                <Button on_click=close>{localized(common::cancel)}</Button>
                <Button kind=ButtonKind::Primary disabled=submission.busy on_click=save>
                    {localized(common::save)}
                </Button>
            </DialogActions>
        </DialogForm>
    }
}

/// What the app found out about a series by itself.
#[component]
fn Findings(series: SeriesView, detected_label: String) -> impl IntoView {
    let language = use_language();
    let amount = format::money(series.amount_cents);
    let detected = move || {
        let language = language.get();
        let cadence = texts::cadence_label(language, series.cadence);
        texts::detected_as(language, &detected_label, cadence, &amount)
    };
    let last_month = series.last_date.calendar_month();
    let ended = move || {
        let language = language.get();
        texts::ended_explanation(language, &format::month(language, last_month))
    };
    view! {
        <p class="secondary">{detected}</p>
        {series
            .amount_change
            .map(|change| {
                view! {
                    <p class="secondary">{move || change_text(language.get(), change)}</p>
                }
            })}
        {(!series.is_active).then(|| view! { <p class="secondary">{ended}</p> })}
    }
}

/// The hidden series; each can be shown again.
#[component]
fn HiddenSeries(
    dialog: RwSignal<Option<SeriesDialog>>,
    hidden: Memo<Vec<SeriesView>>,
) -> impl IntoView {
    let vault = expect_context::<VaultData>();
    let submission = Submission::new();
    let unhide = move |origin: &SeriesOrigin| {
        if let SeriesOrigin::Detected { merchant_key, .. } = origin.clone() {
            submission.run(
                async move { api::set_series_hidden(&merchant_key, false).await },
                move |()| vault.changed(),
            );
        }
    };
    let row = move |series: SeriesView| {
        let origin = series.origin.clone();
        let label = series.label.clone();
        let is_ended = !series.is_active;
        view! {
            <li class="hidden-series" class:ended=is_ended>
                <SeriesContent series />
                <Button
                    kind=ButtonKind::Quiet
                    disabled=submission.busy
                    on_click=move || unhide(&origin)
                >
                    {localized(texts::unhide)}
                    <span class="visually-hidden">{label}</span>
                </Button>
            </li>
        }
    };
    let rows = move || {
        let hidden = hidden.get();
        if hidden.is_empty() {
            view! { <p class="secondary">{localized(texts::nothing_hidden)}</p> }.into_any()
        } else {
            let rows = hidden.into_iter().map(row).collect_view();
            view! { <ul class="series-list">{rows}</ul> }.into_any()
        }
    };
    view! {
        {rows}
        <SubmissionError submission />
        <DialogActions>
            <Button kind=ButtonKind::Primary on_click=move || dialog.set(None)>
                {localized(common::done)}
            </Button>
        </DialogActions>
    }
}
