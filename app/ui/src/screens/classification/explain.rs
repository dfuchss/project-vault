//! Why a transaction, or any text, gets its category: what to explain, and the answer.

use super::explain_step::OpenSteps;
use super::explanation::ExplanationPanel;
use super::labels::CategoryTag;
use super::load::{Loaded, Placeholder};
use super::rules::TYPING_PAUSE;
use crate::api;
use crate::components::card::Card;
use crate::components::empty_state::EmptyState;
use crate::components::fields::{AmountInput, TextInput};
use crate::components::search_field::SearchField;
use crate::components::segmented::Segmented;
use crate::components::virtual_list::VirtualList;
use crate::format;
use crate::i18n::classification as texts;
use crate::state::{Shell, localized};
use crate::vault_data::VaultData;
use leptos::prelude::*;
use vault_protocol::{ExplainRequest, ExplanationView, ListFilter, TransactionRow};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Transaction,
    FreeText,
}

/// A question with everything its answer depends on.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Question {
    request: ExplainRequest,
    vault_version: u32,
    settings_version: u32,
}

#[derive(Clone, Copy)]
pub(super) struct ExplainState {
    data: VaultData,
    /// Of all accounts, whatever profile is chosen: the question is about a row, not an account.
    rows: Loaded<u32, Vec<TransactionRow>>,
    explanation: Loaded<Question, ExplanationView>,
    mode: RwSignal<Mode>,
    search: RwSignal<String>,
    selected: RwSignal<Option<String>>,
    text: RwSignal<String>,
    amount: RwSignal<Option<i64>>,
    settings_version: RwSignal<u32>,
    open_steps: OpenSteps,
}

impl ExplainState {
    pub(super) fn new() -> Self {
        let shell = expect_context::<Shell>();
        Self {
            data: expect_context(),
            rows: Loaded::new(shell),
            explanation: Loaded::new(shell),
            mode: RwSignal::new(Mode::Transaction),
            search: RwSignal::new(String::new()),
            selected: RwSignal::new(None),
            text: RwSignal::new(String::new()),
            amount: RwSignal::new(Some(-2_500)),
            settings_version: RwSignal::new(0),
            open_steps: OpenSteps::new(),
        }
    }

    /// The settings of the models decide, too, so the next look needs a new answer.
    pub(super) fn settings_changed(self) {
        self.settings_version.try_update(|version| *version += 1);
    }

    fn fetch_rows(self) {
        self.rows
            .fetch(self.data.version.get(), api::transactions(None));
    }

    /// None while the input is incomplete.
    fn question(self) -> Option<Question> {
        let request = match self.mode.get() {
            Mode::Transaction => ExplainRequest::Transaction(self.selected.get()?),
            Mode::FreeText => ExplainRequest::Sample {
                text: self.text.get(),
                amount_cents: self.amount.get()?,
            },
        };
        if let ExplainRequest::Sample { text, .. } = &request
            && text.trim().is_empty()
        {
            return None;
        }
        Some(Question {
            request,
            vault_version: self.data.version.get(),
            settings_version: self.settings_version.get(),
        })
    }

    fn ask(self, question: Question) {
        let request = question.request.clone();
        self.explanation
            .fetch(question, async move { api::explain(&request).await });
    }
}

#[component]
pub(super) fn ExplainTab() -> impl IntoView {
    let state = expect_context::<ExplainState>();
    Effect::new(move |_| state.fetch_rows());
    let question = Memo::new(move |_| state.question());
    let ask_later = StoredValue::new_local(leptos::leptos_dom::helpers::debounce(
        TYPING_PAUSE,
        move |()| {
            // The question may have changed or gone during the pause.
            if let Some(question) = question.get_untracked() {
                state.ask(question);
            }
        },
    ));
    Effect::new(move |_| match question.get() {
        None => state.explanation.clear(),
        // A click is one question; typing is many, of which only the last matters.
        Some(question) => match question.request {
            ExplainRequest::Transaction(_) => state.ask(question),
            ExplainRequest::Sample { .. } => ask_later.update_value(|ask| ask(())),
        },
    });
    view! {
        <div class="explain-layout">
            <Card class="explain-input">
                <h2>{localized(texts::explain_input_header)}</h2>
                <Segmented
                    label=localized(texts::explain_input_header)
                    options=vec![
                        (Mode::Transaction, localized(texts::explain_mode_transaction).into()),
                        (Mode::FreeText, localized(texts::explain_mode_free_text).into()),
                    ]
                    value=state.mode
                />
                {move || match state.mode.get() {
                    Mode::Transaction => view! { <TransactionPicker state /> }.into_any(),
                    Mode::FreeText => view! { <SampleInput state /> }.into_any(),
                }}
            </Card>
            <Answer state has_question=Signal::derive(move || question.with(Option::is_some)) />
        </div>
    }
}

#[component]
fn SampleInput(state: ExplainState) -> impl IntoView {
    view! {
        <TextInput
            label=localized(texts::explain_text_label)
            placeholder=localized(texts::test_rule_placeholder)
            value=state.text
        />
        <AmountInput label=localized(texts::explain_amount_label) value=state.amount />
        <p class="secondary classification-hint">{localized(texts::explain_amount_help)}</p>
    }
}

const ROW_HEIGHT: u32 = 60;

#[component]
fn TransactionPicker(state: ExplainState) -> impl IntoView {
    let rows = state.rows.value;
    // Indices, as a copy of 20,000 rows with every typed letter would be slow.
    let shown = Memo::new(move |_| {
        let filter = ListFilter {
            search: state.search.get(),
            ..ListFilter::default()
        };
        rows.with(|rows| rows.as_ref().map_or_default(|rows| filter.apply(rows)))
    });
    let row_at = move |index: usize| {
        rows.with_untracked(|rows| rows.as_ref().and_then(|rows| rows.get(index).cloned()))
    };
    let key = move |index: &usize| {
        row_at(*index).map(|row| (row.id, row.category_id, row.suggested_category_id))
    };
    let is_vault_empty = move || rows.with(|rows| rows.as_ref().is_some_and(Vec::is_empty));
    let empty_text = move || {
        if is_vault_empty() {
            localized(texts::explain_no_transactions)()
        } else {
            localized(texts::explain_no_txn_match)()
        }
    };
    let retry = move || {
        state.rows.forget();
        untrack(|| state.fetch_rows());
    };
    view! {
        <SearchField label=localized(texts::explain_search_placeholder) value=state.search />
        <Show
            when=move || rows.with(Option::is_some)
            fallback=move || view! { <Placeholder failed=state.rows.failed retry /> }
        >
            <Show
                when=move || shown.with(|shown| !shown.is_empty())
                fallback=move || {
                    view! { <EmptyState icon=icondata::LuSearchX title=empty_text /> }
                }
            >
                <div class="explain-rows">
                    <VirtualList
                        label=localized(texts::explain_mode_transaction)
                        items=shown
                        row_height=ROW_HEIGHT
                        key
                        row=move |index| {
                            row_at(index)
                                .map(|row| view! { <PickRow row selected=state.selected /> })
                        }
                    />
                </div>
            </Show>
        </Show>
    }
}

/// A transaction with its category of today, which the user is about to ask about.
#[component]
fn PickRow(row: TransactionRow, selected: RwSignal<Option<String>>) -> impl IntoView {
    let data = expect_context::<VaultData>();
    let own = row.id.clone();
    let is_selected = Memo::new(move |_| selected.with(|selected| selected.as_ref() == Some(&own)));
    let account_id = row.account_id;
    let origin = move || {
        let account = data
            .overview
            .with(|overview| Some(overview.as_ref()?.account(&account_id)?.name.clone()));
        let date = format::date(row.booking_date);
        account.map_or_else(|| date.clone(), |account| format!("{date} · {account}"))
    };
    let title = row
        .counterparty
        .filter(|name| !name.trim().is_empty())
        .unwrap_or(row.purpose);
    let id = row.id;
    let standing = match (row.category_id, row.suggested_category_id) {
        (Some(id), _) => view! { <CategoryTag id /> }.into_any(),
        (None, Some(id)) => view! {
            <span class="secondary">{localized(texts::explain_currently_suggested)}</span>
            <CategoryTag id />
        }
        .into_any(),
        (None, None) => view! {
            <span class="secondary">{localized(texts::explain_uncategorized)}</span>
        }
        .into_any(),
    };
    view! {
        <button
            type="button"
            class="pick-row"
            aria-pressed=move || is_selected.get().to_string()
            on:click=move |_| selected.set(Some(id.clone()))
        >
            <span class="pick-line">
                <span class="ellipsis pick-title">{title}</span>
                <span class="tabular">{format::money(row.amount_cents)}</span>
            </span>
            <span class="pick-line">
                <span class="secondary pick-origin ellipsis">{origin}</span>
                <span class="pick-standing">{standing}</span>
            </span>
        </button>
    }
}

/// The explanation, or what is missing for one.
#[component]
fn Answer(state: ExplainState, has_question: Signal<bool>) -> impl IntoView {
    let Loaded {
        value,
        failed,
        loading,
        ..
    } = state.explanation;
    let prompt = move || match state.mode.get() {
        Mode::Transaction => localized(texts::explain_pick_prompt)(),
        Mode::FreeText => localized(texts::explain_type_prompt)(),
    };
    let retry = move || {
        state.explanation.forget();
        if let Some(question) = untrack(|| state.question()) {
            state.ask(question);
        }
    };
    let view = move || {
        if !has_question.get() {
            return view! {
                <EmptyState icon=icondata::LuRoute title=prompt>
                    <p class="secondary">{localized(texts::explain_intro)}</p>
                </EmptyState>
            }
            .into_any();
        }
        if failed.get() {
            return view! { <Placeholder failed retry /> }.into_any();
        }
        match value.get() {
            Some(explanation) => {
                view! { <ExplanationPanel explanation open_steps=state.open_steps /> }.into_any()
            }
            // The models learn from the whole vault for the first answer.
            None => view! {
                <p class="secondary classification-note" role="status">
                    {localized(texts::explain_building_models)}
                </p>
            }
            .into_any(),
        }
    };
    let is_outdated = move || loading.get() && value.with(Option::is_some);
    view! {
        <div
            class="explain-answer"
            class:outdated=is_outdated
            aria-busy=move || loading.get().to_string()
        >
            <Show when=is_outdated>
                <p class="explain-working" role="status">
                    {localized(texts::explain_computing)}
                </p>
            </Show>
            {view}
        </div>
    }
}
