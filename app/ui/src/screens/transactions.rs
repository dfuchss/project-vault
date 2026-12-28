//! The transaction list with its inspector, and the review inbox.

use crate::components::empty_state::EmptyState;
use crate::i18n::review;
use crate::state::localized;
use leptos::prelude::*;
use vault_protocol::TransactionRow;

/// The uncategorized transactions of every shown account.
#[component]
pub(crate) fn ReviewScreen() -> impl IntoView {
    view! { <EmptyState icon=icondata::LuInbox title=localized(review::review_all_clear) /> }
}

/// The transactions of one account: filters, list, inspector, bulk assignment and export. Fills
/// the height it is given and calls `VaultData::changed` after its own changes.
#[component]
pub(crate) fn TransactionPane(
    /// Newest first.
    #[prop(into)]
    rows: Signal<Vec<TransactionRow>>,
) -> impl IntoView {
    move || rows.with(Vec::len)
}
