//! The overview: totals, spending, cash flow, recurring series and the forecast.

use crate::components::empty_state::EmptyState;
use crate::i18n::main_screen;
use crate::state::localized;
use leptos::prelude::*;

#[component]
pub(crate) fn DashboardScreen() -> impl IntoView {
    view! { <EmptyState icon=icondata::LuLayoutDashboard title=localized(main_screen::add_account_to_start) /> }
}
