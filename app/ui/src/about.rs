//! The About dialog: name, version, what the app does with the network, the updates, the
//! installation and the third-party notices. Its button in the top bar shows a dot while an
//! update waits; on macOS the menu bar opens it, too.

use crate::api;
use crate::components::button::{Button, ButtonKind, IconButton};
use crate::components::dialog::{DialogActions, Modal};
use crate::components::icon::Icon;
use crate::i18n::{about as texts, shell, use_language};
use crate::state::{Shell, localized};
use crate::tauri;
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::de::IgnoredAny;
use tauri_self_install_leptos::{
    InstallState, MenuEntryState, SelfInstallSection, provide_offline_self_install,
    provide_self_install,
};
use tauri_self_update_leptos::{UpdateStatus, UpdatesSection, use_update_status};
use vault_protocol::ABOUT_EVENT;

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Compiled in, as on Linux and Windows the app is a single file that could not bring them along.
const NOTICES: &str = concat!(
    include_str!("../../../THIRD_PARTY_NOTICES.md"),
    "\n\n",
    include_str!("../../../crates/classification/EMBEDDING_MODEL_NOTICE.txt"),
);

/// Whether the About dialog is open.
#[derive(Clone, Copy)]
pub(crate) struct About(RwSignal<bool>);

impl About {
    /// Provides the dialog's state, the updater's status and the installer as contexts.
    pub(crate) fn provide(shell: Shell) {
        let open = RwSignal::new(false);
        provide_context(Self(open));
        provide_update_status();
        provide_installer();
        spawn_local(async move {
            let show = move |_: IgnoredAny| open.set(true);
            shell.report(tauri::listen(ABOUT_EVENT, show).await);
        });
    }
}

/// Debug builds, and with them the UI tests, have no updater: they show its offline status and
/// never ask for it. The feature `update-testing` (with the app's) connects them.
fn provide_update_status() {
    if cfg!(debug_assertions) && !cfg!(feature = "update-testing") {
        tauri_self_update_leptos::provide_offline_update_status();
    } else {
        tauri_self_update_leptos::provide_update_status();
    }
}

/// Debug builds, and with them the UI tests, install nothing: they show the state of an app that
/// is not installed and never ask the backend.
fn provide_installer() {
    if cfg!(debug_assertions) {
        provide_offline_self_install(InstallState {
            menu_entry: Some(MenuEntryState::NotInstalled),
            ..InstallState::default()
        });
    } else {
        provide_self_install();
    }
}

#[component]
pub(crate) fn AboutButton() -> impl IntoView {
    let About(open) = expect_context();
    let language = use_language();
    let status = use_update_status();
    let update_waits = Memo::new(move |_| {
        status.with(|status| status.as_ref().is_some_and(UpdateStatus::has_update))
    });
    let label = move || {
        if update_waits.get() {
            texts::about_with_update(language.get())
        } else {
            texts::about(language.get())
        }
    };
    view! {
        <span class="about-button" class:update-waits=update_waits>
            <IconButton icon=icondata::LuInfo label on_click=move || open.set(true) />
        </span>
    }
}

#[component]
pub(crate) fn AboutDialog() -> impl IntoView {
    let About(open) = expect_context();
    let close = move || open.set(false);
    view! {
        <Modal open on_close=close title=localized(texts::about)>
            <AppIdentity />
            <p>{localized(texts::privacy)}</p>
            <Updates />
            <Installation />
            <Notices />
            <Actions close />
        </Modal>
    }
}

#[component]
fn AppIdentity() -> impl IntoView {
    let language = use_language();
    view! {
        <div class="about-app">
            <img src="/assets/app-icon.png" alt="" />
            <div>
                <p class="about-name">"Project Vault"</p>
                <p class="tabular">{move || texts::version(language.get(), VERSION)}</p>
                <p class="secondary about-license">{localized(texts::license)}</p>
            </div>
        </div>
    }
}

#[component]
fn Updates() -> impl IntoView {
    let language = use_language();
    view! {
        <section class="about-updates">
            {move || view! { <UpdatesSection labels=texts::update_labels(language.get()) /> }}
            <p class="note">{localized(texts::checks_when_asked)}</p>
        </section>
    }
}

/// The section of the self-install library, empty where there is nothing to offer.
#[component]
fn Installation() -> impl IntoView {
    let language = use_language();
    view! {
        <section class="about-install">
            {move || view! { <SelfInstallSection labels=texts::install_labels(language.get()) /> }}
        </section>
    }
}

/// The notices are English, whatever the language of the app.
#[component]
fn Notices() -> impl IntoView {
    view! {
        <details class="about-notices">
            <summary>{localized(texts::third_party_notices)}</summary>
            <pre lang="en" tabindex="0" role="region" aria-label=localized(texts::third_party_notices)>
                {NOTICES}
            </pre>
        </details>
    }
}

#[component]
fn Actions(close: impl Fn() + Copy + Send + 'static) -> impl IntoView {
    let shell_state = expect_context::<Shell>();
    let open_repository = move || {
        spawn_local(async move {
            shell_state.report(api::open_repository().await);
        });
    };
    view! {
        <DialogActions>
            <Button kind=ButtonKind::Quiet on_click=open_repository>
                {localized(texts::source_code)}
                <Icon icon=icondata::LuExternalLink />
            </Button>
            // Focused first, so that Enter neither asks GitHub nor opens the browser.
            <button type="button" class="button primary" autofocus on:click=move |_| close()>
                {localized(shell::close)}
            </button>
        </DialogActions>
    }
}
