//! The profiles and accounts in the sidebar.

use super::add_account::AddAccountDialog;
use super::labels::{OwnerNames, account_icon, profile_color};
use super::profiles::{AddProfileDialog, ManageProfilesDialog};
use crate::api::Hint;
use crate::components::button::{Button, ButtonKind, IconButton};
use crate::components::callout::Callout;
use crate::components::chip::{Badge, BadgeKind, Dot};
use crate::components::icon::Icon;
use crate::format;
use crate::i18n::dialogs::{self, account_type_label};
use crate::i18n::{Language, common, shell as texts, use_language};
use crate::screens::{Navigation, Screen};
use crate::state::{Shell, localized};
use crate::vault_data::VaultData;
use leptos::html;
use leptos::prelude::*;
use vault_protocol::{AccountSummary, ProfileView};
use web_sys::{ScrollIntoViewOptions, ScrollLogicalPosition};

#[component]
pub(crate) fn SidebarSections() -> impl IntoView {
    view! {
        <ProfileSection />
        <AccountSection />
    }
}

/// A title with the buttons of its section.
#[component]
fn SectionHeading(title: fn(Language) -> &'static str, children: Children) -> impl IntoView {
    view! {
        <div class="sidebar-heading">
            <h2 class="overline">{localized(title)}</h2>
            {children()}
        </div>
    }
}

#[component]
fn ProfileSection() -> impl IntoView {
    let shell = expect_context::<Shell>();
    let data = expect_context::<VaultData>();
    let adding = RwSignal::new(false);
    let managing = RwSignal::new(false);
    // None until the vault's data is there, so that no hint flashes up.
    let has_profiles = Memo::new(move |_| {
        data.overview
            .with(|overview| Some(!overview.as_ref()?.profiles.is_empty()))
    });
    let content = move || {
        match has_profiles.get() {
        None => ().into_any(),
        Some(true) => view! { <ProfileFilter /> }.into_any(),
        Some(false) => view! {
            <Show
                when=move || shell.hint_visible(Hint::Profiles)
                fallback=|| view! { <p class="secondary">{localized(common::no_profiles_short)}</p> }
            >
                <Callout
                    title=localized(common::no_profiles_title)
                    on_dismiss=move || shell.dismiss_hint(Hint::Profiles)
                >
                    <p>{localized(common::no_profiles_body)}</p>
                    <Button kind=ButtonKind::Primary on_click=move || adding.set(true)>
                        {localized(common::add_profile_action)}
                    </Button>
                </Callout>
            </Show>
        }
        .into_any(),
    }
    };
    view! {
        <SectionHeading title=common::profiles>
            <Show when=move || has_profiles.get() == Some(true)>
                <IconButton
                    icon=icondata::LuSettings2
                    label=localized(dialogs::manage_profiles_title)
                    on_click=move || managing.set(true)
                />
            </Show>
            <IconButton
                icon=icondata::LuPlus
                label=localized(dialogs::add_profile_title)
                on_click=move || adding.set(true)
            />
        </SectionHeading>
        {content}
        <AddProfileDialog open=adding />
        <ManageProfilesDialog open=managing />
    }
}

/// Shows the accounts of everyone or of one profile.
#[component]
fn ProfileFilter() -> impl IntoView {
    let data = expect_context::<VaultData>();
    let profiles = move || {
        data.overview.with(|overview| {
            let overview = overview.as_ref();
            overview.map_or_else(Vec::new, |overview| overview.profiles.clone())
        })
    };
    view! {
        <div class="profile-filter" role="group" aria-label=localized(common::profiles)>
            <FilterChip profile=None />
            <For
                each=profiles
                key=|profile| {
                    (profile.id.clone(), profile.name.clone(), profile.color.clone())
                }
                children=|profile| view! { <FilterChip profile=Some(profile) /> }
            />
        </div>
    }
}

/// The filter for `profile`; None stands for all.
#[component]
fn FilterChip(profile: Option<ProfileView>) -> impl IntoView {
    let data = expect_context::<VaultData>();
    let dot = profile
        .as_ref()
        .map(|profile| view! { <Dot color=profile_color(profile) /> });
    let (id, name) = profile.map(|profile| (profile.id, profile.name)).unzip();
    let id = StoredValue::new(id);
    let is_chosen = move || id.with_value(|id| data.profile.with(|chosen| chosen == id));
    let language = use_language();
    view! {
        <button
            type="button"
            class="filter-chip"
            aria-pressed=move || is_chosen().to_string()
            on:click=move |_| data.profile.set(id.get_value())
        >
            {dot}
            <span class="ellipsis">
                {move || name.clone().unwrap_or_else(|| common::all(language.get()).to_owned())}
            </span>
        </button>
    }
}

#[component]
fn AccountSection() -> impl IntoView {
    let data = expect_context::<VaultData>();
    let adding = RwSignal::new(false);
    // None until the vault's data is there.
    let account_ids = Memo::new(move |_| {
        data.overview.with(|overview| {
            let overview = overview.as_ref()?;
            data.profile.with(|profile| {
                let accounts = overview.accounts_of(profile.as_deref());
                Some(
                    accounts
                        .map(|account| account.id.clone())
                        .collect::<Vec<_>>(),
                )
            })
        })
    });
    let is_empty =
        Memo::new(move |_| account_ids.with(|ids| ids.as_ref().is_some_and(Vec::is_empty)));
    view! {
        <SectionHeading title=common::accounts>
            <IconButton
                icon=icondata::LuPlus
                label=localized(dialogs::add_account_title)
                on_click=move || adding.set(true)
            />
        </SectionHeading>
        <Show when=move || is_empty.get()>
            <NoAccounts adding />
        </Show>
        <ul class="account-cards">
            <For
                each=move || account_ids.get().unwrap_or_default()
                key=Clone::clone
                children=|id| view! { <AccountCard id /> }
            />
        </ul>
        <AddAccountDialog open=adding />
    }
}

/// Says why there are no accounts: none at all, or none of the chosen profile.
#[component]
fn NoAccounts(adding: RwSignal<bool>) -> impl IntoView {
    let shell = expect_context::<Shell>();
    let data = expect_context::<VaultData>();
    let language = use_language();
    let is_filtered = Memo::new(move |_| data.profile.with(Option::is_some));
    let pick = move |filtered: fn(Language) -> &'static str, all: fn(Language) -> &'static str| {
        move || {
            if is_filtered.get() {
                filtered(language.get())
            } else {
                all(language.get())
            }
        }
    };
    view! {
        <Show
            when=move || shell.hint_visible(Hint::Accounts)
            fallback=|| view! { <p class="secondary">{localized(common::no_accounts_short)}</p> }
        >
            <Callout
                title=pick(common::no_accounts_for_profile_title, common::no_accounts_title)
                on_dismiss=move || shell.dismiss_hint(Hint::Accounts)
            >
                <p>{pick(common::no_accounts_for_profile_body, common::add_account_body)}</p>
                <Show when=move || !is_filtered.get()>
                    <Button kind=ButtonKind::Primary on_click=move || adding.set(true)>
                        {localized(common::add_account_action)}
                    </Button>
                </Show>
            </Callout>
        </Show>
    }
}

/// An account with its balance, which opens its screen.
#[component]
fn AccountCard(id: String) -> impl IntoView {
    let data = expect_context::<VaultData>();
    let navigation = expect_context::<Navigation>();
    let target = Screen::Account(id.clone());
    let opened = target.clone();
    let is_open = Memo::new(move |_| navigation.screen.with(|screen| *screen == target));
    let account = Memo::new(move |_| {
        data.overview
            .with(|overview| overview.as_ref()?.account(&id).cloned())
    });
    let button = NodeRef::<html::Button>::new();
    // A new account can be opened while its card is out of sight.
    Effect::new(move |_| {
        if let Some(button) = button.get().filter(|_| is_open.get()) {
            let nearest = ScrollIntoViewOptions::new();
            nearest.set_block(ScrollLogicalPosition::Nearest);
            button.scroll_into_view_with_scroll_into_view_options(&nearest);
        }
    });
    view! {
        <li>
            <button
                type="button"
                class="account-card"
                node_ref=button
                aria-current=move || is_open.get().then_some("page")
                on:click=move |_| navigation.screen.set(opened.clone())
            >
                {move || account.get().map(|account| view! { <CardHead account /> })}
                <span class="account-foot">
                    <span class="owners">
                        <OwnerNames account />
                    </span>
                    <span class="account-balance tabular">
                        {move || {
                            let balance = account.with(|account| account.as_ref()?.balance_cents);
                            balance.map_or_else(|| "—".to_owned(), format::money)
                        }}
                    </span>
                </span>
            </button>
        </li>
    }
}

/// The name, the kind and the bank of an account, and how many transactions wait for a category.
#[component]
fn CardHead(account: AccountSummary) -> impl IntoView {
    let language = use_language();
    let kind = account_type_label(account.account_type);
    let details = match account.institution {
        Some(institution) => format!("{kind} · {institution}"),
        None => kind.to_owned(),
    };
    let count = account.uncategorized_count;
    let waiting = (count > 0).then(|| {
        let text = move || texts::without_category(language.get(), count);
        view! {
            <span data-tooltip=text>
                <Badge kind=BadgeKind::Accent>
                    <span aria-hidden="true">{count}</span>
                    <span class="visually-hidden">{text}</span>
                </Badge>
            </span>
        }
    });
    view! {
        <span class="account-head">
            <Icon icon=account_icon(account.account_type) />
            <span class="account-title">
                <span class="account-name ellipsis">{account.name}</span>
                <span class="account-kind ellipsis">{details}</span>
            </span>
            {waiting}
        </span>
    }
}
