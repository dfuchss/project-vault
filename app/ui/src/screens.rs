//! Which screen is open. To add one: a variant of [`Screen`], its view in [`CurrentScreen`] and a
//! `NavigationItem` in the sidebar (`frame.rs`).

mod accounts;
mod classification;
mod dashboard;
mod transactions;

use crate::vault_data::VaultData;
use leptos::prelude::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Screen {
    Overview,
    Review,
    Classification,
    /// The account with this id.
    Account(String),
}

#[derive(Clone, Copy)]
pub(crate) struct Navigation {
    pub screen: RwSignal<Screen>,
    /// How many transactions wait in the review inbox, which is hidden at zero.
    pub review_pending: Memo<usize>,
}

impl Navigation {
    /// Provides the navigation as a context.
    pub(crate) fn provide(data: VaultData) {
        let navigation = Self {
            screen: RwSignal::new(Screen::Overview),
            review_pending: Memo::new(move |_| data.pending_reviews()),
        };
        provide_context(navigation);
        Effect::new(move |_| {
            if navigation.is_stranded(data) {
                navigation.screen.set(Screen::Overview);
            }
        });
    }

    /// Whether the open screen has vanished from the sidebar: the review inbox with its last
    /// entry, or an account that was deleted or does not belong to the chosen profile.
    fn is_stranded(self, data: VaultData) -> bool {
        self.screen.with(|screen| match screen {
            Screen::Review => self.review_pending.get() == 0,
            Screen::Account(id) => data.overview.with(|overview| {
                overview.as_ref().is_some_and(|overview| {
                    data.profile.with(|profile| {
                        !overview
                            .accounts_of(profile.as_deref())
                            .any(|account| account.id == *id)
                    })
                })
            }),
            Screen::Overview | Screen::Classification => false,
        })
    }
}

/// The open screen.
#[component]
pub(crate) fn CurrentScreen() -> impl IntoView {
    let navigation = expect_context::<Navigation>();
    // A change of the account opens a new screen, so that no selection or filter is carried over.
    let screen = Memo::new(move |_| navigation.screen.get());
    move || match screen.get() {
        Screen::Overview => dashboard::DashboardScreen().into_any(),
        Screen::Review => transactions::ReviewScreen().into_any(),
        Screen::Classification => classification::ClassificationScreen().into_any(),
        Screen::Account(id) => view! { <accounts::AccountScreen account_id=id /> }.into_any(),
    }
}
