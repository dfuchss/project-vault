//! The start screen: creates or opens a vault, or one of the recent ones.

use crate::about::AboutButton;
use crate::api::{self, CallError, OpenVault, RecentVault};
use crate::components::button::{Button, ButtonKind, IconButton};
use crate::components::card::Card;
use crate::components::chip::{Badge, BadgeKind};
use crate::frame::{AppearanceButtons, Brand};
use crate::i18n::{common, errors, shell as texts, use_language};
use crate::state::{Shell, localized};
use leptos::prelude::*;
use leptos::task::spawn_local;

/// What the picker does, and why it last failed.
#[derive(Clone, Copy)]
struct Picker {
    shell: Shell,
    error: RwSignal<Option<CallError>>,
    busy: RwSignal<bool>,
}

impl Picker {
    fn create(self) {
        let title = common::create_vault(use_language().get_untracked());
        self.run(async move {
            match api::choose_new_vault(title).await? {
                Some(path) => api::create_vault(path).await.map(Some),
                None => Ok(None),
            }
        });
    }

    fn open(self) {
        let title = common::open_vault(use_language().get_untracked());
        self.run(async move {
            match api::choose_vault(title).await? {
                Some(path) => api::open_vault(path).await.map(Some),
                None => Ok(None),
            }
        });
    }

    fn open_recent(self, path: String) {
        self.run(async move { api::open_vault(path).await.map(Some) });
    }

    /// Opens what `choose` yields; one at a time.
    fn run(self, choose: impl Future<Output = Result<Option<OpenVault>, CallError>> + 'static) {
        if self.busy.get_untracked() {
            return;
        }
        self.busy.set(true);
        self.error.set(None);
        spawn_local(async move {
            let result = choose.await;
            self.busy.set(false);
            match result {
                Ok(Some(vault)) => self.shell.opened(vault),
                Ok(None) => {}
                Err(error) => self.error.set(Some(error)),
            }
        });
    }

    fn forget(self, path: String) {
        self.error.set(None);
        spawn_local(async move {
            if let Some(settings) = self.shell.report(api::forget_recent_vault(path).await) {
                self.shell.settings.set(settings);
            }
        });
    }
}

#[component]
pub(crate) fn VaultPicker() -> impl IntoView {
    let shell = expect_context::<Shell>();
    let picker = Picker {
        shell,
        error: RwSignal::new(None),
        busy: RwSignal::new(false),
    };
    let language = use_language();
    let error_text = move || {
        picker
            .error
            .with(|error| Some(errors::call_error(language.get(), error.as_ref()?)))
    };
    view! {
        <main class="picker">
            <div class="picker-tools">
                <AppearanceButtons />
                <AboutButton />
            </div>
            <Card class="picker-card">
                <h1 class="picker-brand">
                    <Brand />
                </h1>
                <p class="secondary">{localized(common::vault_tagline)}</p>
                <div class="picker-actions">
                    <Button
                        kind=ButtonKind::Primary
                        disabled=picker.busy
                        on_click=move || picker.create()
                    >
                        {localized(common::create_vault)}
                    </Button>
                    <Button disabled=picker.busy on_click=move || picker.open()>
                        {localized(common::open_ellipsis)}
                    </Button>
                </div>
                <RecentVaults picker />
                <div role="alert">
                    {move || error_text().map(|text| view! { <p class="form-error">{text}</p> })}
                </div>
            </Card>
        </main>
    }
}

#[component]
fn RecentVaults(picker: Picker) -> impl IntoView {
    let recent = Memo::new(move |_| {
        picker
            .shell
            .settings
            .with(|settings| settings.recent_vaults.clone())
    });
    view! {
        <Show when=move || recent.with(|recent| !recent.is_empty())>
            <h2 class="overline" id="recent-vaults">
                {localized(common::recent)}
            </h2>
            <ul class="recent-vaults" aria-labelledby="recent-vaults">
                <For
                    each=move || recent.get()
                    key=|vault| (vault.path.clone(), vault.exists)
                    children=move |vault| view! { <RecentRow picker vault /> }
                />
            </ul>
        </Show>
    }
}

#[component]
fn RecentRow(picker: Picker, vault: RecentVault) -> impl IntoView {
    let language = use_language();
    let RecentVault {
        path,
        name,
        folder,
        exists,
    } = vault;
    let forget_name = name.clone();
    let forget_path = path.clone();
    view! {
        <li class="recent-vault">
            <button
                type="button"
                class="recent-open"
                disabled=!exists
                on:click=move |_| picker.open_recent(path.clone())
            >
                <span class="recent-name ellipsis">{name}</span>
                <span class="recent-folder ellipsis">{folder}</span>
            </button>
            {(!exists)
                .then(|| {
                    view! { <Badge kind=BadgeKind::Danger>{localized(common::missing)}</Badge> }
                })}
            <IconButton
                icon=icondata::LuX
                label=move || texts::forget_vault(language.get(), &forget_name)
                on_click=move || picker.forget(forget_path.clone())
            />
        </li>
    }
}
