//! The rows, worked with the pointer or the keyboard.

use super::correction::Corrections;
use super::line::{TransactionLine, acceptable_suggestion};
use super::state::ListState;
use crate::components::button::{Button, IconButton};
use crate::components::empty_state::EmptyState;
use crate::components::virtual_list::{Cursor, VirtualList};
use crate::i18n::{account_detail, review, transactions, use_language};
use crate::state::localized;
use crate::vault_data::VaultData;
use leptos::prelude::*;
use vault_protocol::TransactionRow;
use wasm_bindgen::JsCast;
use web_sys::KeyboardEvent;

const ROW_HEIGHT: u32 = 54;

/// The shown rows, or why there are none.
#[component]
pub(super) fn TransactionList(
    /// Names the account of each row.
    show_accounts: bool,
    is_inbox: Signal<bool>,
) -> impl IntoView {
    let state = expect_context::<ListState>();
    let corrections = expect_context::<Corrections>();
    let data = expect_context::<VaultData>();
    let is_empty = Memo::new(move |_| state.visible.with(Vec::is_empty));
    let cursor = Cursor {
        active: state.active.into(),
        on_move: Callback::new(move |step| state.move_to(step)),
        is_picked: Callback::new(move |place| state.is_picked(place)),
    };
    let row_at = move |index: usize| state.rows.with_untracked(|rows| rows.get(index).cloned());
    view! {
        <div
            class="txn-list"
            node_ref=state.list
            on:keydown=move |event| handle_key(&event, state, corrections, data)
        >
            <Show when=move || !is_empty.get() fallback=move || view! { <NoRows is_inbox /> }>
                <VirtualList
                    label=localized(transactions::transactions)
                    items=state.visible
                    row_height=ROW_HEIGHT
                    // What of a row can change besides its place; the names come from the overview.
                    key=move |listed| {
                        row_at(listed.index)
                            .map(|row| (row.id, row.category_id, row.suggested_category_id))
                    }
                    row=move |listed| {
                        row_at(listed.index).map(|row| view! { <ListRow row show_accounts /> })
                    }
                    cursor
                />
            </Show>
        </div>
    }
}

#[component]
fn NoRows(is_inbox: Signal<bool>) -> impl IntoView {
    let state = expect_context::<ListState>();
    move || {
        let has_none = state.rows.with(Vec::is_empty);
        if has_none && is_inbox.get() {
            let title = localized(review::review_all_clear);
            view! { <EmptyState icon=icondata::LuCircleCheck title /> }.into_any()
        } else if has_none {
            let title = localized(account_detail::no_transactions_import);
            view! { <EmptyState icon=icondata::LuReceiptText title /> }.into_any()
        } else {
            let title = localized(account_detail::no_transactions_match_filter);
            view! {
                <EmptyState icon=icondata::LuSearchX title>
                    <Button on_click=move || state.filters.clear()>
                        {localized(transactions::clear_filters)}
                    </Button>
                </EmptyState>
            }
            .into_any()
        }
    }
}

#[component]
fn ListRow(row: TransactionRow, show_accounts: bool) -> impl IntoView {
    let state = expect_context::<ListState>();
    let id = StoredValue::new(row.id.clone());
    let suggestion = row.clone();
    view! {
        // The row says whether it is picked (`aria-selected`), so this is only for the pointer.
        <span
            class="txn-pick"
            role="gridcell"
            on:click=move |event| state.toggle(&id.get_value(), event.shift_key())
        >
            <span class="tick" />
        </span>
        <div
            class="txn-cell"
            role="gridcell"
            on:click=move |_| state.opened.set(Some(id.get_value()))
        >
            <TransactionLine row show_account=show_accounts>
                <SuggestionButtons row=suggestion />
            </TransactionLine>
        </div>
    }
}

/// Accepts or drops the suggestion of a row in place. The keyboard has `A` and `X` for that.
#[component]
fn SuggestionButtons(row: TransactionRow) -> impl IntoView {
    if row.category_id.is_some() || row.suggested_category_id.is_none() {
        return None;
    }
    let corrections = expect_context::<Corrections>();
    let data = expect_context::<VaultData>();
    let language = use_language();
    let row = StoredValue::new(row);
    let acceptable = Memo::new(move |_| row.with_value(|row| acceptable_suggestion(data, row)));
    let accept = move || {
        if let Some(category_id) = acceptable.get_untracked() {
            corrections.propose(row.with_value(|row| row.id.clone()), category_id);
        }
    };
    let buttons = view! {
        // Not a click on the row, which would open it.
        <span class="txn-suggestion" on:click=|event| event.stop_propagation()>
            <Show when=move || acceptable.with(Option::is_some)>
                <IconButton
                    icon=icondata::LuCheck
                    label=move || transactions::accept_suggestion(language.get())
                    on_click=accept
                />
            </Show>
            <IconButton
                icon=icondata::LuX
                label=move || transactions::dismiss_suggestion(language.get())
                on_click=move || row.with_value(|row| corrections.dismiss(row))
            />
        </span>
    };
    Some(buttons)
}

/// Handles a key while the list has the focus. The list itself moves the cursor.
fn handle_key(event: &KeyboardEvent, state: ListState, corrections: Corrections, data: VaultData) {
    let is_on_list = event
        .target()
        .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
        .is_some_and(|element| element.get_attribute("role").as_deref() == Some("grid"));
    // Holding a key must not file one row after the other.
    if !is_on_list || event.repeat() {
        return;
    }
    let with_command = event.meta_key() || event.ctrl_key();
    let key = event.key().to_lowercase();
    if key == "a" && with_command {
        event.prevent_default();
        state.pick_all_visible();
        return;
    }
    let has_picks = !state.picked.with_untracked(Vec::is_empty);
    if key == "enter" && has_picks {
        event.prevent_default();
        state.bulk_picker_open.set(true);
        return;
    }
    let Some(row) = state.opened_row.get_untracked().filter(|_| !with_command) else {
        return;
    };
    match key.as_str() {
        "enter" => state.picker_open.set(true),
        " " => state.toggle(&row.id, false),
        "a" => {
            if let Some(category_id) = acceptable_suggestion(data, &row) {
                corrections.propose(row.id, category_id);
            }
        }
        "x" => corrections.dismiss(&row),
        "escape" => state.close_inspector(),
        _ => return,
    }
    event.prevent_default();
}
