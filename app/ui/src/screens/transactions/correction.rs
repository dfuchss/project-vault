//! Setting the category of one transaction, and the question whether to apply it to others.

use super::state::ListState;
use crate::api;
use crate::components::button::{Button, ButtonKind};
use crate::components::dialog::{DialogActions, Modal};
use crate::components::fields::TextInput;
use crate::i18n::{classification, main_screen, use_language};
use crate::state::{Shell, localized};
use crate::vault_data::VaultData;
use leptos::leptos_dom::helpers::TimeoutHandle;
use leptos::prelude::*;
use leptos::task::spawn_local;
use std::time::Duration;
use vault_protocol::{CorrectionOutcome, TransactionRow, is_valid_keyword};

/// How long the user must pause typing before the matches are counted.
const TYPING_PAUSE: Duration = Duration::from_millis(200);

/// A choice that others look alike for, so the user decides how far it reaches.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Correction {
    transaction_id: String,
    category_id: String,
    keyword: String,
    other_matches: usize,
}

#[derive(Clone, Copy)]
pub(super) struct Corrections {
    state: ListState,
    shell: Shell,
    data: VaultData,
    pending: RwSignal<Option<Correction>>,
}

impl Corrections {
    pub(super) fn new(state: ListState) -> Self {
        Self {
            state,
            shell: expect_context(),
            data: expect_context(),
            pending: RwSignal::new(None),
        }
    }

    /// Sets the category, or asks first if others look alike.
    pub(super) fn propose(self, transaction_id: String, category_id: String) {
        // The control that was used may go away with the change.
        self.state.focus_list();
        spawn_local(async move {
            let answer = api::propose_category(&transaction_id, &category_id).await;
            match self.shell.report(answer) {
                Some(CorrectionOutcome::Applied) => self.filed(&transaction_id),
                Some(CorrectionOutcome::NeedsConfirmation {
                    keyword,
                    other_matches,
                }) => drop(self.pending.try_set(Some(Correction {
                    transaction_id,
                    category_id,
                    keyword,
                    other_matches,
                }))),
                None => {}
            }
        });
    }

    /// Drops the suggestion of a row that has one.
    pub(super) fn dismiss(self, row: &TransactionRow) {
        if row.category_id.is_some() || row.suggested_category_id.is_none() {
            return;
        }
        self.state.focus_list();
        let id = row.id.clone();
        spawn_local(async move {
            if self
                .shell
                .report(api::dismiss_suggestion(&id).await)
                .is_some()
            {
                self.filed(&id);
            }
        });
    }

    fn filed(self, transaction_id: &str) {
        // The screen may be left by now.
        if self.pending.is_disposed() {
            return;
        }
        self.state.remember_filed(transaction_id);
        self.data.changed();
    }

    /// Closing the dialog means "only this one", as the category is picked already. Does nothing
    /// if the question is answered.
    fn apply_to_one(self) {
        let Some(correction) = self.pending.try_update(Option::take).flatten() else {
            return;
        };
        spawn_local(async move {
            let id = &correction.transaction_id;
            let answer = api::apply_to_one(id, &correction.category_id).await;
            if self.shell.report(answer).is_some() {
                self.filed(id);
            }
        });
    }

    fn apply_and_learn(self, keyword: String) {
        let Some(correction) = self.pending.try_update(Option::take).flatten() else {
            return;
        };
        spawn_local(async move {
            let id = &correction.transaction_id;
            let answer =
                api::apply_and_learn(id, &correction.category_id, Some(keyword.trim())).await;
            if self.shell.report(answer).is_some() {
                self.filed(id);
            }
        });
    }
}

/// Asks whether a correction applies to the other matching transactions, too.
#[component]
pub(super) fn CorrectionDialog() -> impl IntoView {
    let corrections = expect_context::<Corrections>();
    let pending = corrections.pending;
    view! {
        <Modal
            open=Signal::derive(move || pending.with(Option::is_some))
            on_close=move || corrections.apply_to_one()
            title=localized(main_screen::apply_to_similar_title)
        >
            {pending
                .get_untracked()
                .map(|correction| view! { <CorrectionForm correction /> })}
        </Modal>
    }
}

#[component]
fn CorrectionForm(correction: Correction) -> impl IntoView {
    let corrections = expect_context::<Corrections>();
    let language = use_language();
    let category = StoredValue::new(category_name(corrections.data, &correction.category_id));
    let keyword = RwSignal::new(correction.keyword.clone());
    let counted = count_matches(corrections.shell, correction, keyword);
    let is_valid = Memo::new(move |_| keyword.with(|keyword| is_valid_keyword(keyword)));
    // The number for the keyword as typed now; None while it is being counted.
    let others = Memo::new(move |_| {
        counted.with(|(text, count)| {
            keyword
                .with(|keyword| keyword.trim() == text)
                .then_some(*count)
        })
    });
    let reach = move || {
        let language = language.get();
        let category = category
            .get_value()
            .unwrap_or_else(|| main_screen::this_category_fallback(language).to_owned());
        match others.get() {
            _ if !is_valid.get() => {
                main_screen::apply_to_similar_needs_keyword(language).to_owned()
            }
            None => main_screen::counting_matches(language).to_owned(),
            Some(0) => main_screen::apply_to_similar_no_others(language, &category),
            Some(count) => main_screen::apply_to_similar_count(language, count, &category),
        }
    };
    let apply_label = move || match others.get() {
        Some(count) if count > 0 => main_screen::apply_to_all(language.get(), count + 1),
        _ => main_screen::remember_rule_only(language.get()).to_owned(),
    };
    view! {
        <p>{localized(main_screen::apply_to_similar_intro)}</p>
        <TextInput label=localized(classification::keyword_label) value=keyword />
        <p class="secondary correction-help">{localized(classification::keyword_rule_help)}</p>
        <p class="secondary correction-reach" aria-live="polite">
            {reach}
        </p>
        <DialogActions>
            <Button on_click=move || corrections.apply_to_one()>
                {localized(main_screen::only_this_one)}
            </Button>
            <Button
                kind=ButtonKind::Primary
                disabled=Signal::derive(move || !is_valid.get() || others.get().is_none())
                on_click=move || corrections.apply_and_learn(keyword.get_untracked())
            >
                {apply_label}
            </Button>
        </DialogActions>
    }
}

fn category_name(data: VaultData, id: &str) -> Option<String> {
    data.overview
        .with_untracked(|overview| Some(overview.as_ref()?.category(id)?.name.clone()))
}

/// The keyword counted last, trimmed, and how many other transactions it reaches. Counts again
/// once the user pauses typing.
fn count_matches(
    shell: Shell,
    correction: Correction,
    keyword: RwSignal<String>,
) -> RwSignal<(String, usize)> {
    let counted = RwSignal::new((correction.keyword.clone(), correction.other_matches));
    let correction = StoredValue::new(correction);
    let timer = StoredValue::new(None::<TimeoutHandle>);
    let stop = move || {
        if let Some(timer) = timer.try_update_value(Option::take).flatten() {
            timer.clear();
        }
    };
    let count = move |text: String| {
        let correction = correction.get_value();
        spawn_local(async move {
            let (id, category) = (&correction.transaction_id, &correction.category_id);
            let answer = api::count_keyword_matches(id, category, &text).await;
            let is_current =
                keyword.try_with_untracked(|keyword| keyword.trim() == text) == Some(true);
            if is_current && let Some(count) = shell.report(answer) {
                counted.set((text, count));
            }
        });
    };
    Effect::new(move |_| {
        let text = keyword.with(|keyword| keyword.trim().to_owned());
        stop();
        if is_valid_keyword(&text) && counted.with_untracked(|(known, _)| *known != text) {
            let started = set_timeout_with_handle(move || count(text), TYPING_PAUSE);
            timer.set_value(started.ok());
        }
    });
    on_cleanup(stop);
    counted
}
