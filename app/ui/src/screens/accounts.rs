//! The screen of one account, its import and its Depot.

use crate::screens::transactions::TransactionPane;
use leptos::prelude::*;

#[component]
pub(crate) fn AccountScreen(account_id: String) -> impl IntoView {
    let _ = account_id;
    view! { <TransactionPane rows=Vec::new() /> }
}
