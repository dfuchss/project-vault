//! The control room of the automatic categorization.

use crate::components::empty_state::EmptyState;
use crate::i18n::classification;
use crate::state::localized;
use leptos::prelude::*;

#[component]
pub(crate) fn ClassificationScreen() -> impl IntoView {
    view! { <EmptyState icon=icondata::LuTags title=localized(classification::no_accounts_to_classify) /> }
}
