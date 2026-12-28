//! What every screen shares: the settings, the open vault and the toasts. A screen gets it with
//! `expect_context::<Shell>()`.

use crate::api::{self, CallError, Hint, OpenVault, Settings, Theme};
use crate::components::toast::Toasts;
use crate::i18n::{Language, errors, use_language};
use leptos::prelude::*;
use leptos::task::spawn_local;

#[derive(Clone, Copy)]
pub(crate) struct Shell {
    /// Whether the settings and the vault's state have arrived.
    pub loaded: RwSignal<bool>,
    pub settings: RwSignal<Settings>,
    pub vault: RwSignal<Option<OpenVault>>,
    pub toasts: Toasts,
}

impl Shell {
    /// Creates the state and provides it, the language and the toasts as contexts.
    pub(crate) fn provide() -> Self {
        let shell = Self {
            loaded: RwSignal::new(false),
            settings: RwSignal::new(Settings::default()),
            vault: RwSignal::new(None),
            toasts: Toasts::provide(),
        };
        let language = Memo::new(move |_| shell.settings.with(|settings| settings.language));
        provide_context::<Signal<Language>>(language.into());
        provide_context(shell);
        let theme = Memo::new(move |_| shell.settings.with(|settings| settings.theme));
        Effect::new(move |_| mark_page(theme.get(), language.get()));
        shell
    }

    /// Fetches the settings and the vault that was open at the last exit.
    pub(crate) fn load(self) {
        spawn_local(async move {
            if let Some(settings) = self.report(api::settings().await) {
                self.settings.set(settings);
            }
            if let Some(vault) = self.report(api::vault_status().await) {
                self.vault.set(vault);
            }
            self.loaded.set(true);
        });
    }

    /// The value of a command, or None after a toast that says why it failed.
    pub(crate) fn report<T>(self, result: Result<T, CallError>) -> Option<T> {
        result
            .map_err(|error| {
                let language = self.settings.with_untracked(|settings| settings.language);
                self.toasts.error(errors::call_error(language, &error));
            })
            .ok()
    }

    pub(crate) fn set_theme(self, theme: Theme) {
        self.settings.update(|settings| settings.theme = theme);
        spawn_local(async move {
            self.report(api::set_theme(theme).await);
        });
    }

    pub(crate) fn set_language(self, language: Language) {
        self.settings
            .update(|settings| settings.language = language);
        spawn_local(async move {
            self.report(api::set_language(language).await);
        });
    }

    pub(crate) fn hint_visible(self, hint: Hint) -> bool {
        self.settings
            .with(|settings| !settings.dismissed_hints.contains(&hint))
    }

    pub(crate) fn dismiss_hint(self, hint: Hint) {
        self.settings
            .update(|settings| settings.dismissed_hints.push(hint));
        spawn_local(async move {
            self.report(api::dismiss_hint(hint).await);
        });
    }

    pub(crate) fn close_vault(self) {
        spawn_local(async move {
            if self.report(api::close_vault().await).is_none() {
                return;
            }
            // The list of recent vaults changed when this one was opened.
            if let Some(settings) = self.report(api::settings().await) {
                self.settings.set(settings);
            }
            self.vault.set(None);
        });
    }
}

/// Puts the theme and the language on the page's root element, for the styles and for screen
/// readers. Without `data-theme`, the styles follow the system.
fn mark_page(theme: Theme, language: Language) {
    let Some(root) = document().document_element() else {
        return;
    };
    let _ = root.set_attribute("lang", language.tag());
    let _ = match theme {
        Theme::System => root.remove_attribute("data-theme"),
        Theme::Light => root.set_attribute("data-theme", "light"),
        Theme::Dark => root.set_attribute("data-theme", "dark"),
    };
}

/// A text in the user's language that follows a switch: `label=localized(common::save)`.
pub(crate) fn localized(
    text: fn(Language) -> &'static str,
) -> impl Fn() -> &'static str + Copy + Send + Sync + 'static {
    let language = use_language();
    move || text(language.get())
}
