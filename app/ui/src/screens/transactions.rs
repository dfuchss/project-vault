//! The transaction list with its inspector, and the review inbox.

mod bulk;
mod category_picker;
mod correction;
mod export;
mod filters;
mod inspector;
mod line;
mod list;
mod pane;
mod review;
mod state;

pub(crate) use review::ReviewScreen;

use crate::api;
use crate::components::button::Button;
use crate::i18n::{account_detail, main_screen, use_language};
use crate::state::Shell;
use crate::vault_data::VaultData;
use leptos::prelude::*;
use leptos::task::spawn_local;
use pane::Pane;
use vault_protocol::{TransactionRow, pending_count};

/// The transactions of one account: filters, list, inspector, bulk assignment and export. Fills
/// the height it is given and calls `VaultData::changed` after its own changes.
#[component]
pub(crate) fn TransactionPane(
    /// Newest first.
    #[prop(into)]
    rows: Signal<Vec<TransactionRow>>,
) -> impl IntoView {
    view! {
        <Pane rows>
            <CategorizeButton rows />
        </Pane>
    }
}

/// Lets the rules and the models look at what is still open, as after an import.
#[component]
fn CategorizeButton(rows: Signal<Vec<TransactionRow>>) -> impl IntoView {
    let shell = expect_context::<Shell>();
    let data = expect_context::<VaultData>();
    let language = use_language();
    let pending = Memo::new(move |_| rows.with(|rows| pending_count(rows)));
    let busy = RwSignal::new(false);
    let categorize = move || {
        let Some(account_id) =
            rows.with_untracked(|rows| rows.first().map(|row| row.account_id.clone()))
        else {
            return;
        };
        busy.set(true);
        spawn_local(async move {
            let answer = api::classify_account(&account_id).await;
            let outcome = shell.report(answer);
            // Its last progress.
            shell.progress.set(None);
            let _ = busy.try_set(false);
            if let Some(outcome) = outcome.filter(|_| !data.version.is_disposed()) {
                shell.toasts.success(main_screen::categorize_result(
                    language.get_untracked(),
                    outcome.committed,
                    outcome.suggested,
                ));
                data.changed();
            }
        });
    };
    let label = move || {
        if busy.get() {
            main_screen::categorizing(language.get()).to_owned()
        } else {
            account_detail::categorize_n(language.get(), pending.get())
        }
    };
    view! {
        <Show when=move || pending.get() != 0>
            <Button disabled=busy on_click=categorize>
                {label}
            </Button>
        </Show>
    }
}
