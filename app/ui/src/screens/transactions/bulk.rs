//! The line above the list: how many rows there are, or what to do with the picked ones. Both
//! share one place, so that picking a row moves none.

use super::category_picker::CategoryPicker;
use super::state::ListState;
use crate::api;
use crate::components::button::{Button, ButtonKind};
use crate::i18n::{Language, account_detail, common, transactions, use_language};
use crate::state::{Shell, localized};
use crate::vault_data::VaultData;
use leptos::prelude::*;
use leptos::task::spawn_local;
use vault_protocol::BulkAssignment;

/// `children` are actions of the screen, shown while nothing is picked.
#[component]
pub(super) fn ListHead(#[prop(optional)] children: Option<ChildrenFn>) -> impl IntoView {
    let state = expect_context::<ListState>();
    let language = use_language();
    let title = move || {
        let language = language.get();
        let total = state.rows.with(Vec::len);
        let shown = state.visible.with(Vec::len);
        let count = if shown == total {
            total.to_string()
        } else {
            account_detail::count_of(language, shown, total)
        };
        account_detail::transactions_header(language, &count)
    };
    let has_picks = Memo::new(move |_| !state.picked.with(Vec::is_empty));
    let children = StoredValue::new(children);
    view! {
        <div class="txn-head">
            <PickAll />
            <Show
                when=move || has_picks.get()
                fallback=move || {
                    view! {
                        <h2 class="ellipsis">{title}</h2>
                        {children.with_value(|children| children.as_ref().map(|children| children()))}
                    }
                }
            >
                <BulkActions />
            </Show>
        </div>
    }
}

/// The checkbox that picks every shown row, or clears the picks if every one is picked.
#[component]
fn PickAll() -> impl IntoView {
    let state = expect_context::<ListState>();
    let shown = move || state.visible.with(Vec::len);
    let picked = Memo::new(move |_| state.picked_visible());
    let all_picked = Memo::new(move |_| shown() > 0 && picked.get() == shown());
    let some_picked = move || picked.get() > 0 && !all_picked.get();
    view! {
        <label class="txn-pick" data-tooltip=localized(transactions::select_all_matching)>
            <input
                type="checkbox"
                class="tick"
                aria-label=localized(transactions::select_all_matching)
                disabled=move || shown() == 0
                prop:checked=all_picked
                prop:indeterminate=some_picked
                on:change=move |_| {
                    if all_picked.get_untracked() {
                        state.clear_picks();
                    } else {
                        state.pick_all_visible();
                    }
                }
            />
        </label>
    }
}

#[component]
fn BulkActions() -> impl IntoView {
    let state = expect_context::<ListState>();
    let shell = expect_context::<Shell>();
    let data = expect_context::<VaultData>();
    let language = use_language();
    let count = move || {
        let picked = state.picked.with(Vec::len);
        let hidden = picked.saturating_sub(state.picked_visible());
        if hidden == 0 {
            transactions::selected_count(language.get(), picked)
        } else {
            transactions::selected_count_hidden(language.get(), picked, hidden)
        }
    };
    let amounts = Signal::derive(move || {
        state
            .picked
            .with(|rows| rows.iter().map(|row| row.amount_cents).collect::<Vec<_>>())
    });
    view! {
        <strong class="ellipsis" aria-live="polite">
            {count}
        </strong>
        <CategoryPicker
            amounts_cents=amounts
            value=Signal::stored(None::<String>)
            open=state.bulk_picker_open
            label=localized(transactions::category_prefix_short)
            placeholder=localized(transactions::assign_category)
            active=Signal::stored(true)
            on_select=Callback::new(move |category_id| assign(state, shell, data, category_id))
        />
        <Button
            kind=ButtonKind::Quiet
            on_click=move || {
                state.clear_picks();
                state.focus_list();
            }
        >
            {localized(transactions::clear_selection)}
        </Button>
    }
}

/// Gives the category to every picked row. That teaches no rule.
fn assign(state: ListState, shell: Shell, data: VaultData, category_id: String) {
    let ids: Vec<String> = state
        .picked
        .with_untracked(|rows| rows.iter().map(|row| row.id.clone()).collect());
    state.focus_list();
    spawn_local(async move {
        let answer = api::assign_category(&ids, &category_id).await;
        let Some(assignment) = shell.report(answer) else {
            return;
        };
        if state.opened.is_disposed() {
            return;
        }
        if let Some(opened) = state.opened.get_untracked().filter(|id| ids.contains(id)) {
            state.remember_filed(&opened);
        }
        state.clear_picks();
        confirm(shell, data, assignment);
        data.changed();
    });
}

/// Says what the assignment did and offers to undo it.
fn confirm(shell: Shell, data: VaultData, assignment: BulkAssignment) {
    let language = current_language(shell);
    let category = data
        .overview
        .with_untracked(|overview| {
            let category = overview.as_ref()?.category(&assignment.category_id)?;
            Some(category.name.clone())
        })
        .unwrap_or_default();
    let text = transactions::bulk_assigned(language, assignment.previous.len(), &category);
    shell
        .toasts
        .undoable(text, common::undo(language), move || {
            undo(shell, data, assignment.clone());
        });
}

fn undo(shell: Shell, data: VaultData, assignment: BulkAssignment) {
    // The toast can outlive the open vault.
    if data.version.is_disposed() {
        return;
    }
    spawn_local(async move {
        let undone = shell.report(api::undo_assignment(&assignment).await);
        if undone.is_some() && !data.version.is_disposed() {
            let count = assignment.previous.len();
            let language = current_language(shell);
            shell
                .toasts
                .info(transactions::bulk_undone(language, count));
            data.changed();
        }
    });
}

fn current_language(shell: Shell) -> Language {
    shell.settings.with_untracked(|settings| settings.language)
}
