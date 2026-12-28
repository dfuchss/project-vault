//! What every screen shares: the settings, the open vault and the toasts. A screen gets it with
//! `expect_context::<Shell>()`.

use crate::api::{self, CallError, Hint, OpenVault, Settings, Theme};
use crate::components::toast::Toasts;
use crate::i18n::{Language, errors, use_language};
use crate::tauri;
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use serde::de::IgnoredAny;
use vault_protocol::{EMBEDDER_EVENT, EmbedderStatus, PROGRESS_EVENT, Progress};

#[derive(Clone, Copy)]
pub(crate) struct Shell {
    /// Whether the settings and the vault's state have arrived.
    pub loaded: RwSignal<bool>,
    pub settings: RwSignal<Settings>,
    pub vault: RwSignal<Option<OpenVault>>,
    pub toasts: Toasts,
    /// The latest progress of a long command. Whoever starts one sets it to None before and
    /// after.
    pub progress: RwSignal<Option<Progress>>,
    /// Whether suggestions by meaning work; None while the model is loading.
    pub embedder_available: RwSignal<Option<bool>>,
    /// Files from outside over the window. A screen that takes them sets it back to None.
    pub file_drag: RwSignal<Option<FileDrag>>,
}

/// Files dragged from the file manager.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FileDrag {
    Hovering,
    /// Let go over the window: the paths.
    Dropped(Vec<String>),
}

/// The payload of Tauri's event for dropped files.
#[derive(Deserialize)]
struct DroppedFiles {
    paths: Vec<String>,
}

impl Shell {
    /// Creates the state and provides it, the language and the toasts as contexts.
    pub(crate) fn provide() -> Self {
        let shell = Self {
            loaded: RwSignal::new(false),
            settings: RwSignal::new(Settings::default()),
            vault: RwSignal::new(None),
            toasts: Toasts::provide(),
            progress: RwSignal::new(None),
            embedder_available: RwSignal::new(None),
            file_drag: RwSignal::new(None),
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
        self.listen_to_backend();
        spawn_local(async move {
            if let Some(settings) = self.report(api::settings().await) {
                self.settings.set(settings);
            }
            if let Some(Some(vault)) = self.report(api::vault_status().await) {
                self.opened(vault);
            }
            self.loaded.set(true);
        });
    }

    fn listen_to_backend(self) {
        spawn_local(async move {
            let progress = move |progress| self.progress.set(Some(progress));
            self.report(tauri::listen(PROGRESS_EVENT, progress).await);
            let embedder = move |status: EmbedderStatus| {
                self.embedder_available.set(Some(status.available));
            };
            self.report(tauri::listen(EMBEDDER_EVENT, embedder).await);
            let enter = move |_: IgnoredAny| self.file_drag.set(Some(FileDrag::Hovering));
            self.report(tauri::listen("tauri://drag-enter", enter).await);
            let leave = move |_: IgnoredAny| self.file_drag.set(None);
            self.report(tauri::listen("tauri://drag-leave", leave).await);
            let dropped =
                move |files: DroppedFiles| self.file_drag.set(Some(FileDrag::Dropped(files.paths)));
            self.report(tauri::listen("tauri://drag-drop", dropped).await);
        });
    }

    /// Shows the vault that the backend has opened.
    pub(crate) fn opened(self, vault: OpenVault) {
        if let Some(error) = vault.settings_error.clone() {
            self.report(Err::<(), _>(CallError::Command(error)));
        }
        self.vault.set(Some(vault));
        // The event of a model loaded before the page listened is gone, so ask too.
        self.embedder_available.set(None);
        spawn_local(async move {
            if let Some(available) = self.report(api::embedding_available().await) {
                self.embedder_available.set(Some(available));
            }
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
            // The vault may be closed even if that could not be remembered.
            self.report(api::close_vault().await);
            let Some(vault) = self.report(api::vault_status().await) else {
                return;
            };
            // The list of recent vaults changed when this one was opened.
            if let Some(settings) = self.report(api::settings().await) {
                self.settings.set(settings);
            }
            self.vault.set(vault);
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
