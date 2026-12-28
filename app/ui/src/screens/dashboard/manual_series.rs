//! Recurring series the user adds. The amount comes from an existing counterparty and is never
//! typed; the user sets how often it recurs, the next date, the name and the category.

use super::money_class;
use super::series_dialog::SeriesDialog;
use crate::api::{self, CallError};
use crate::components::button::{Button, ButtonKind};
use crate::components::dialog::DialogActions;
use crate::components::fields::{DateInput, TextInput};
use crate::components::search_field::SearchField;
use crate::components::select::{Choice, SelectPill};
use crate::components::submission::{DialogForm, Submission, SubmissionError};
use crate::components::virtual_list::VirtualList;
use crate::format;
use crate::i18n::{Language, common, dashboard as texts, errors, use_language};
use crate::state::{Shell, localized};
use crate::vault_data::VaultData;
use leptos::html;
use leptos::prelude::*;
use leptos::task::spawn_local;
use vault_protocol::{
    Cadence, CalendarDate, CategoryView, ManualSeriesInput, SeriesCandidate, SeriesView,
    category_allowed_for_amount,
};
use wasm_bindgen::JsCast;

const CANDIDATE_HEIGHT: u32 = 52;

/// The fields of the form at its start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct SeriesDraft {
    label: String,
    category_id: Option<String>,
    cadence: Cadence,
    amount_cents: i64,
    next_date: Option<CalendarDate>,
    /// The last payment of a candidate, from which the next date follows until the user types one.
    last_date: Option<CalendarDate>,
}

impl SeriesDraft {
    pub(super) fn of_series(series: SeriesView) -> Self {
        Self {
            label: series.label,
            category_id: series.category_id,
            cadence: series.cadence,
            amount_cents: series.amount_cents,
            next_date: Some(series.next_date),
            last_date: None,
        }
    }

    fn of_candidate(candidate: SeriesCandidate) -> Self {
        let cadence = Cadence::Monthly;
        Self {
            label: candidate.label,
            category_id: candidate.category_id,
            cadence,
            amount_cents: candidate.amount_cents,
            next_date: candidate.last_date.plus_months(cadence.months()),
            last_date: Some(candidate.last_date),
        }
    }
}

/// The counterparties whose name contains `query`, whatever the case.
fn matching(candidates: &[SeriesCandidate], query: &str) -> Vec<SeriesCandidate> {
    let query = query.trim().to_lowercase();
    candidates
        .iter()
        .filter(|candidate| candidate.label.to_lowercase().contains(&query))
        .cloned()
        .collect()
}

/// The first step: which counterparty the series is about.
#[component]
pub(super) fn CandidatePicker(dialog: RwSignal<Option<SeriesDialog>>) -> impl IntoView {
    let vault = expect_context::<VaultData>();
    let language = use_language();
    let query = RwSignal::new(String::new());
    let candidates = RwSignal::new(None::<Result<Vec<SeriesCandidate>, CallError>>);
    let profile = vault.profile.get_untracked();
    spawn_local(async move {
        let answer = api::series_candidates(profile.as_deref()).await;
        // The dialog may be closed by now.
        let _ = candidates.try_set(Some(answer));
    });
    let found = Memo::new(move |_| {
        candidates.with(|candidates| match candidates {
            Some(Ok(candidates)) => query.with(|query| matching(candidates, query)),
            _ => Vec::new(),
        })
    });
    let nothing_found = move || {
        candidates.with(|answer| matches!(answer, Some(Ok(_)))) && found.with(Vec::is_empty)
    };
    let error = move || {
        candidates.with(|candidates| match candidates {
            Some(Err(error)) => Some(errors::call_error(language.get(), error)),
            _ => None,
        })
    };
    view! {
        <SearchField label=localized(texts::search_counterparty) value=query />
        <div class="candidates">
            {move || error().map(|error| view! { <p class="form-error" role="alert">{error}</p> })}
            <Show when=nothing_found>
                <p class="secondary" role="status">{localized(texts::no_matching_transactions)}</p>
            </Show>
            <Show when=move || !found.with(Vec::is_empty)>
                <VirtualList
                    label=localized(texts::counterparties)
                    items=found
                    row_height=CANDIDATE_HEIGHT
                    key=|candidate: &SeriesCandidate| {
                        (candidate.label.clone(), candidate.amount_cents)
                    }
                    row=move |candidate| view! { <CandidateRow candidate dialog /> }
                />
            </Show>
        </div>
        <DialogActions>
            <Button on_click=move || dialog.set(None)>{localized(common::cancel)}</Button>
        </DialogActions>
    }
}

#[component]
fn CandidateRow(
    candidate: SeriesCandidate,
    dialog: RwSignal<Option<SeriesDialog>>,
) -> impl IntoView {
    let language = use_language();
    let (transactions, last_date) = (candidate.transactions, format::date(candidate.last_date));
    let label = candidate.label.clone();
    let amount_cents = candidate.amount_cents;
    let pick = move |_| {
        let draft = SeriesDraft::of_candidate(candidate.clone());
        dialog.set(Some(SeriesDialog::Add(draft)));
    };
    view! {
        <button type="button" class="candidate" on:click=pick>
            <span class="two-lines">
                <span class="ellipsis">{label}</span>
                <span class="secondary">
                    {move || texts::candidate_subtitle(language.get(), transactions, &last_date)}
                </span>
            </span>
            <span class=format!(
                "amount {}",
                money_class(amount_cents),
            )>{format::money(amount_cents)}</span>
        </button>
    }
}

/// What the user can change of a series.
#[derive(Clone, Copy)]
struct Fields {
    name: RwSignal<String>,
    cadence: RwSignal<Cadence>,
    next_date: RwSignal<Option<CalendarDate>>,
    category_id: RwSignal<Option<String>>,
}

impl Fields {
    fn new(draft: &SeriesDraft) -> Self {
        Self {
            name: RwSignal::new(draft.label.clone()),
            cadence: RwSignal::new(draft.cadence),
            next_date: RwSignal::new(draft.next_date),
            category_id: RwSignal::new(draft.category_id.clone()),
        }
    }

    /// The series, once the name and the date are there.
    fn input(self, amount_cents: i64) -> Option<ManualSeriesInput> {
        let label = self.name.with(|name| name.trim().to_owned());
        Some(ManualSeriesInput {
            label: Some(label).filter(|label| !label.is_empty())?,
            category_id: self.category_id.get(),
            cadence: self.cadence.get(),
            amount_cents,
            next_date: self.next_date.get()?,
        })
    }

    /// Changes the cadence and, unless the user has set another, the date that follows from it.
    fn set_cadence(self, cadence: Cadence, last_date: Option<CalendarDate>) {
        let due_after = |cadence: Cadence| last_date?.plus_months(cadence.months());
        let before = self.cadence.get_untracked();
        if last_date.is_some() && self.next_date.get_untracked() == due_after(before) {
            self.next_date.set(due_after(cadence));
        }
        self.cadence.set(cadence);
    }
}

/// Adds a series, or changes the one with the `id`.
#[component]
pub(super) fn ManualSeriesForm(
    dialog: RwSignal<Option<SeriesDialog>>,
    draft: SeriesDraft,
    id: Option<String>,
) -> impl IntoView {
    let vault = expect_context::<VaultData>();
    let submission = Submission::new();
    let fields = Fields::new(&draft);
    let amount_cents = draft.amount_cents;
    let is_new = id.is_none();
    let id = StoredValue::new(id);
    let done = move |()| {
        dialog.set(None);
        vault.changed();
    };
    let save = move || {
        let Some(input) = untrack(|| fields.input(amount_cents)) else {
            return;
        };
        let call = async move {
            match id.get_value() {
                Some(id) => api::update_manual_series(&id, &input).await,
                None => api::add_manual_series(&input).await.map(|_| ()),
            }
        };
        submission.run(call, done);
    };
    let is_incomplete = move || fields.input(amount_cents).is_none() || submission.busy.get();
    view! {
        <DialogForm on_submit=save>
            <SeriesFields fields draft=draft.clone() />
            <SubmissionError submission />
            <DialogActions>
                {if is_new {
                    let back = move || dialog.set(Some(SeriesDialog::PickCandidate));
                    view! { <Button on_click=back>{localized(common::back)}</Button> }.into_any()
                } else {
                    view! { <DeleteButton dialog submission draft id /> }.into_any()
                }}
                <Button on_click=move || dialog.set(None)>{localized(common::cancel)}</Button>
                <Button
                    kind=ButtonKind::Primary
                    disabled=Signal::derive(is_incomplete)
                    on_click=save
                >
                    {localized(common::save)}
                </Button>
            </DialogActions>
        </DialogForm>
    }
}

/// Deletes the series at once, as it can be taken back.
#[component]
fn DeleteButton(
    dialog: RwSignal<Option<SeriesDialog>>,
    submission: Submission,
    draft: SeriesDraft,
    id: StoredValue<Option<String>>,
) -> impl IntoView {
    let vault = expect_context::<VaultData>();
    let shell = expect_context::<Shell>();
    let language = use_language();
    let deleted = draft.next_date.map(|next_date| ManualSeriesInput {
        label: draft.label,
        category_id: draft.category_id,
        cadence: draft.cadence,
        amount_cents: draft.amount_cents,
        next_date,
    });
    let delete = move || {
        let Some(id) = id.get_value() else {
            return;
        };
        let deleted = deleted.clone();
        submission.run(
            async move { api::delete_manual_series(&id).await },
            move |()| {
                dialog.set(None);
                vault.changed();
                if let Some(series) = deleted {
                    offer_undo(shell, vault, language.get_untracked(), series);
                }
            },
        );
    };
    view! {
        <Button kind=ButtonKind::Danger disabled=submission.busy on_click=delete>
            {localized(common::delete)}
        </Button>
    }
}

fn offer_undo(shell: Shell, vault: VaultData, language: Language, series: ManualSeriesInput) {
    let text = texts::series_deleted(language, &series.label);
    let restore = move || {
        // Another vault may be open by now.
        if vault.version.is_disposed() {
            return;
        }
        let series = series.clone();
        spawn_local(async move {
            let restored = shell.report(api::add_manual_series(&series).await);
            if restored.is_some() && !vault.version.is_disposed() {
                vault.changed();
            }
        });
    };
    shell.toasts.undoable(text, common::undo(language), restore);
}

#[component]
fn SeriesFields(fields: Fields, draft: SeriesDraft) -> impl IntoView {
    let vault = expect_context::<VaultData>();
    let language = use_language();
    let amount_cents = draft.amount_cents;
    let last_date = draft.last_date;
    let own_category = StoredValue::new(draft.category_id);
    let cadences = Signal::derive(move || {
        Cadence::ALL
            .iter()
            .map(|&cadence| Choice::new(cadence, texts::cadence_label(language.get(), cadence)))
            .collect::<Vec<_>>()
    });
    let categories = Memo::new(move |_| {
        vault.overview.with(|overview| {
            let categories = overview
                .as_ref()
                .map_or(&[][..], |overview| &overview.categories);
            own_category.with_value(|own| {
                category_choices(language.get(), categories, amount_cents, own.as_deref())
            })
        })
    });
    // The most frequent category of a counterparty may not fit the sign of its median amount.
    let chosen = fields.category_id.get_untracked();
    if categories.with_untracked(|all| !all.iter().any(|choice| choice.value == chosen)) {
        fields.category_id.set(None);
    }
    let form = NodeRef::<html::Div>::new();
    focus_first_field(form);
    view! {
        <div class="series-fields" node_ref=form>
            <div>
                <p class="field-caption">{localized(texts::amount_from_transaction)}</p>
                <strong class=format!(
                    "series-amount {}",
                    money_class(amount_cents),
                )>{format::money(amount_cents)}</strong>
            </div>
            <TextInput label=localized(common::name) value=fields.name />
            <div class="pill-field">
                <SelectPill
                    label=localized(texts::cadence)
                    choices=cadences
                    value=Signal::derive(move || Some(fields.cadence.get()))
                    on_select=move |cadence| fields.set_cadence(cadence, last_date)
                />
                <SelectPill
                    label=localized(texts::category_prefix)
                    choices=categories
                    value=Signal::derive(move || Some(fields.category_id.get()))
                    on_select=move |category| fields.category_id.set(category)
                />
            </div>
            <DateInput label=localized(texts::next_date_label) value=fields.next_date />
        </div>
    }
}

/// No category, or one that fits the sign of the amount. A disabled one is offered only if the
/// series has it already (`own`).
fn category_choices(
    language: Language,
    categories: &[CategoryView],
    amount_cents: i64,
    own: Option<&str>,
) -> Vec<Choice<Option<String>>> {
    let fitting = categories
        .iter()
        .filter(|category| category_allowed_for_amount(amount_cents, category.kind))
        .filter(|category| category.enabled || own == Some(category.id.as_str()))
        .map(|category| {
            let choice = Choice::new(Some(category.id.clone()), category.name.clone());
            match &category.color {
                Some(color) => choice.with_color(color.clone()),
                None => choice,
            }
        });
    std::iter::once(Choice::new(None, common::none(language)))
        .chain(fitting)
        .collect()
}

/// Puts the focus into the first field of a form that replaced another content of an open
/// dialog; the browser only does so when the dialog opens.
fn focus_first_field(form: NodeRef<html::Div>) {
    Effect::new(move |_| {
        let field = form
            .get()
            .and_then(|form| form.query_selector("input").ok().flatten())
            .and_then(|field| field.dyn_into::<web_sys::HtmlElement>().ok());
        if let Some(field) = field {
            let _ = field.focus();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use vault_protocol::CategoryKind;

    fn candidate(label: &str) -> SeriesCandidate {
        SeriesCandidate {
            label: label.to_owned(),
            amount_cents: -4_990,
            last_date: CalendarDate::new(2026, 1, 31).unwrap(),
            category_id: None,
            transactions: 2,
        }
    }

    #[test]
    fn candidates_are_found_by_a_part_of_their_name() {
        let all = [candidate("Bäckerei Ähre"), candidate("Stadtwerke")];
        assert_eq!(matching(&all, " ähre ").len(), 1);
        assert_eq!(matching(&all, "").len(), 2);
        assert_eq!(matching(&all, "xyz").len(), 0);
    }

    #[test]
    fn the_next_date_follows_the_cadence_until_the_user_sets_one() {
        Owner::new().with(|| {
            let date = |year, month, day| CalendarDate::new(year, month, day);
            let draft = SeriesDraft::of_candidate(candidate("Versicherung"));
            let fields = Fields::new(&draft);
            assert_eq!(fields.next_date.get_untracked(), date(2026, 2, 28));
            fields.set_cadence(Cadence::Yearly, draft.last_date);
            assert_eq!(fields.next_date.get_untracked(), date(2027, 1, 31));
            fields.next_date.set(date(2026, 9, 1));
            fields.set_cadence(Cadence::Quarterly, draft.last_date);
            assert_eq!(fields.next_date.get_untracked(), date(2026, 9, 1));
        });
    }

    #[test]
    fn only_fitting_categories_are_offered_but_an_own_one_is_kept() {
        let category = |id: &str, kind, enabled| CategoryView {
            id: id.to_owned(),
            name: id.to_owned(),
            kind,
            color: None,
            enabled,
        };
        let all = [
            category("rent", CategoryKind::Expense, true),
            category("old", CategoryKind::Expense, false),
            category("salary", CategoryKind::Income, true),
        ];
        let offered = |own| -> Vec<Option<String>> {
            category_choices(Language::En, &all, -100, own)
                .into_iter()
                .map(|choice| choice.value)
                .collect()
        };
        let id = |id: &str| Some(id.to_owned());
        assert_eq!(offered(None), [None, id("rent")]);
        assert_eq!(offered(Some("old")), [None, id("rent"), id("old")]);
    }
}
