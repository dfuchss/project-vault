//! A list of transactions with its filters, the inspector and the dialogs of a correction.

use super::bulk::ListHead;
use super::correction::{CorrectionDialog, Corrections};
use super::filters::FilterBar;
use super::inspector::Inspector;
use super::list::TransactionList;
use super::state::ListState;
use crate::screens::classification::ManageCategories;
use leptos::context::Provider;
use leptos::prelude::*;
use vault_protocol::TransactionRow;

/// Fills the height it is given. `children` are actions of the screen beside the title.
#[component]
pub(super) fn Pane(
    rows: Signal<Vec<TransactionRow>>,
    /// Names the account of each row, for lists across several.
    #[prop(optional)]
    show_accounts: bool,
    /// Whether the rows are those still to file, so that having none is good news.
    #[prop(optional)]
    is_inbox: Signal<bool>,
    #[prop(optional)] children: Option<ChildrenFn>,
) -> impl IntoView {
    let state = ListState::new(rows);
    // The picker goes to the inspector's button when it closes. If a key in the list opened it,
    // the keyboard belongs back there.
    let from_list = StoredValue::new(false);
    Effect::new(move |_| {
        let is_open = state.picker_open.get() || state.bulk_picker_open.get();
        if is_open {
            from_list.set_value(state.has_focus());
        } else if from_list.get_value() {
            from_list.set_value(false);
            state.focus_list();
        }
    });
    view! {
        <Provider value=state>
            <Provider value=Corrections::new(state)>
                <div class="txn-pane">
                    <div class="txn-main">
                        <FilterBar />
                        {match children {
                            Some(children) => view! { <ListHead children /> }.into_any(),
                            None => view! { <ListHead /> }.into_any(),
                        }}
                        <TransactionList show_accounts is_inbox />
                    </div>
                    <Inspector show_account=show_accounts />
                </div>
                <CorrectionDialog />
                <ManageCategories open=state.manager_open />
            </Provider>
        </Provider>
    }
}
