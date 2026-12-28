//! The frame around the screens: the top bar and the sidebar.

use crate::api::{Hint, Theme};
use crate::components::button::IconButton;
use crate::components::callout::Callout;
use crate::components::icon::Icon;
use crate::i18n::{classification, common, review, shell as texts, use_language};
use crate::screens::{CurrentScreen, Navigation, Screen};
use crate::state::{Shell, localized};
use crate::vault_data::VaultData;
use leptos::prelude::*;

#[component]
pub(crate) fn Frame() -> impl IntoView {
    Navigation::provide(VaultData::provide(expect_context::<Shell>()));
    view! {
        <div class="frame">
            <TopBar />
            <Sidebar />
            <main class="content">
                <CurrentScreen />
            </main>
        </div>
    }
}

/// The app's icon and name.
#[component]
pub(crate) fn Brand() -> impl IntoView {
    view! {
        <img class="brand-icon" src="/assets/app-icon.png" alt="" />
        <span class="wordmark">"Project "<span>"Vault"</span></span>
    }
}

#[component]
fn TopBar() -> impl IntoView {
    let shell = expect_context::<Shell>();
    let vault_name = move || {
        shell
            .vault
            .with(|vault| vault.as_ref().map(|vault| vault.name.clone()))
    };
    view! {
        <header class="top-bar">
            <Brand />
            <span class="vault-name ellipsis">{vault_name}</span>
            <AppearanceButtons />
            <IconButton
                icon=icondata::LuLogOut
                label=localized(texts::close_vault)
                on_click=move || shell.close_vault()
            />
        </header>
    }
}

/// The language switch and the theme button, which goes through system, light and dark.
#[component]
pub(crate) fn AppearanceButtons() -> impl IntoView {
    let shell = expect_context::<Shell>();
    let language = use_language();
    let theme = Memo::new(move |_| shell.settings.with(|settings| settings.theme));
    let theme_icon = Signal::derive(move || match theme.get() {
        Theme::System => icondata::LuContrast,
        Theme::Light => icondata::LuSun,
        Theme::Dark => icondata::LuMoon,
    });
    let theme_label = move || match theme.get() {
        Theme::System => texts::theme_system(language.get()),
        Theme::Light => texts::theme_light(language.get()),
        Theme::Dark => texts::theme_dark(language.get()),
    };
    let next_theme = move || match theme.get_untracked() {
        Theme::System => Theme::Light,
        Theme::Light => Theme::Dark,
        Theme::Dark => Theme::System,
    };
    let code = move || language.get().pick("EN", "DE");
    view! {
        <button
            type="button"
            class="language-button"
            aria-label=move || {
                format!("{}: {}", common::switch_language_tooltip(language.get()), code())
            }
            data-tooltip=move || common::switch_language_tooltip(language.get())
            on:click=move |_| shell.set_language(language.get_untracked().next())
        >
            <Icon icon=icondata::LuGlobe />
            {code}
        </button>
        <IconButton
            icon=theme_icon
            label=theme_label
            on_click=move || shell.set_theme(next_theme())
        />
    }
}

#[component]
fn Sidebar() -> impl IntoView {
    let navigation = expect_context::<Navigation>();
    let language = use_language();
    let pending = navigation.review_pending;
    view! {
        <nav class="sidebar" aria-label=localized(texts::navigation)>
            <NavigationItem screen=Screen::Overview icon=icondata::LuLayoutDashboard>
                {localized(common::overview)}
            </NavigationItem>
            // Hidden while empty: a permanent "Review (0)" trains the eye to ignore it.
            <Show when=move || pending.get() != 0>
                <NavigationItem screen=Screen::Review icon=icondata::LuInbox>
                    {move || review::review_nav(language.get(), pending.get())}
                </NavigationItem>
            </Show>
            <NavigationItem screen=Screen::Classification icon=icondata::LuTags>
                {localized(classification::classification)}
            </NavigationItem>
            <SidebarSections />
        </nav>
    }
}

/// Profiles and accounts. Still without content: only the hints for a new vault.
#[component]
fn SidebarSections() -> impl IntoView {
    let shell = expect_context::<Shell>();
    view! {
        <h2 class="overline">{localized(common::profiles)}</h2>
        <Show
            when=move || shell.hint_visible(Hint::Profiles)
            fallback=|| view! { <p class="secondary">{localized(common::no_profiles_short)}</p> }
        >
            <Callout
                title=localized(common::no_profiles_title)
                on_dismiss=move || shell.dismiss_hint(Hint::Profiles)
            >
                <p>{localized(common::no_profiles_body)}</p>
            </Callout>
        </Show>
        <h2 class="overline">{localized(common::accounts)}</h2>
        <Show
            when=move || shell.hint_visible(Hint::Accounts)
            fallback=|| view! { <p class="secondary">{localized(common::no_accounts_short)}</p> }
        >
            <Callout
                title=localized(common::no_accounts_title)
                on_dismiss=move || shell.dismiss_hint(Hint::Accounts)
            >
                <p>{localized(common::add_account_body)}</p>
            </Callout>
        </Show>
    }
}

/// An entry of the sidebar that leads to `screen`.
#[component]
fn NavigationItem(screen: Screen, icon: icondata::Icon, children: Children) -> impl IntoView {
    let navigation = expect_context::<Navigation>();
    let target = StoredValue::new(screen);
    let current = move || target.with_value(|target| navigation.screen.with(|open| open == target));
    view! {
        <button
            type="button"
            class="navigation-item"
            aria-current=move || current().then_some("page")
            on:click=move |_| navigation.screen.set(target.get_value())
        >
            <Icon icon />
            <span class="ellipsis">{children()}</span>
        </button>
    }
}
