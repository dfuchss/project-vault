//! Which screen is open. To add one: a variant of [`Screen`], its view in [`CurrentScreen`] and a
//! `NavigationItem` in the sidebar (`frame.rs`).

use crate::components::empty_state::EmptyState;
use crate::i18n::{classification, main_screen, review};
use crate::state::localized;
use leptos::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Screen {
    Overview,
    Review,
    Classification,
}

#[derive(Clone, Copy)]
pub(crate) struct Navigation {
    pub screen: RwSignal<Screen>,
    /// How many transactions wait in the review inbox, which is hidden at zero.
    pub review_pending: RwSignal<usize>,
}

impl Navigation {
    /// Provides the navigation as a context.
    pub(crate) fn provide() {
        let navigation = Self {
            screen: RwSignal::new(Screen::Overview),
            review_pending: RwSignal::new(0),
        };
        provide_context(navigation);
        // The review inbox vanishes from the sidebar with its last entry: do not strand the user.
        Effect::new(move |_| {
            if navigation.review_pending.get() == 0 && navigation.screen.get() == Screen::Review {
                navigation.screen.set(Screen::Overview);
            }
        });
    }
}

/// The open screen. The screens themselves come later; until then, each shows its empty state.
#[component]
pub(crate) fn CurrentScreen() -> impl IntoView {
    let navigation = expect_context::<Navigation>();
    move || match navigation.screen.get() {
        Screen::Overview => view! {
            <EmptyState
                icon=icondata::LuLayoutDashboard
                title=localized(main_screen::add_account_to_start)
            />
        },
        Screen::Review => view! {
            <EmptyState icon=icondata::LuInbox title=localized(review::review_all_clear) />
        },
        Screen::Classification => view! {
            <EmptyState
                icon=icondata::LuTags
                title=localized(classification::no_accounts_to_classify)
            />
        },
    }
}
