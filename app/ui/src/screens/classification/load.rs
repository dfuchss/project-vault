//! Data a tab fetches.

use crate::api::CallError;
use crate::components::button::Button;
use crate::components::empty_state::EmptyState;
use crate::i18n::classification as texts;
use crate::state::{Shell, localized};
use leptos::prelude::*;
use leptos::task::spawn_local;

/// The answer of a command for a `K`, such as the version of the vault. The old answer stays
/// until the new one is there.
pub(super) struct Loaded<K: Send + Sync + 'static, T: Send + Sync + 'static> {
    pub value: RwSignal<Option<T>>,
    /// Whether the latest request failed, which a toast has reported.
    pub failed: RwSignal<bool>,
    /// Whether an answer is on its way.
    pub loading: RwSignal<bool>,
    key: StoredValue<Option<K>>,
    shell: Shell,
}

// Derived, they would ask for `K: Copy` and `T: Copy`.
impl<K: Send + Sync, T: Send + Sync> Clone for Loaded<K, T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<K: Send + Sync, T: Send + Sync> Copy for Loaded<K, T> {}

impl<K: Clone + PartialEq + Send + Sync, T: Send + Sync> Loaded<K, T> {
    pub(super) fn new(shell: Shell) -> Self {
        Self {
            value: RwSignal::new(None),
            failed: RwSignal::new(false),
            loading: RwSignal::new(false),
            key: StoredValue::new(None),
            shell,
        }
    }

    /// Sends `request` unless `key` is what was asked for last. An answer that comes after a
    /// newer request is dropped.
    pub(super) fn fetch(
        self,
        key: K,
        request: impl Future<Output = Result<T, CallError>> + 'static,
    ) {
        if self.key.with_value(|last| last.as_ref() == Some(&key)) {
            return;
        }
        self.key.set_value(Some(key.clone()));
        self.failed.set(false);
        self.loading.set(true);
        spawn_local(async move {
            let answer = request.await;
            if self.key.try_with_value(|last| last.as_ref() == Some(&key)) != Some(true) {
                return;
            }
            self.loading.set(false);
            match self.shell.report(answer) {
                Some(answer) => self.value.set(Some(answer)),
                None => self.failed.set(true),
            }
        });
    }

    /// Forgets the answer, also one on its way.
    pub(super) fn clear(self) {
        self.forget();
        self.value.set(None);
    }

    /// Lets the next [`fetch`](Self::fetch) ask again.
    pub(super) fn forget(self) {
        self.key.set_value(None);
        self.failed.set(false);
        self.loading.set(false);
    }
}

/// What a view shows while there is no data: that it is loading, or that it failed.
#[component]
pub(super) fn Placeholder(
    #[prop(into)] failed: Signal<bool>,
    retry: impl Fn() + Clone + Send + Sync + 'static,
) -> impl IntoView {
    move || {
        if failed.get() {
            let retry = retry.clone();
            view! {
                <EmptyState icon=icondata::LuCircleAlert title=localized(texts::load_failed)>
                    <Button on_click=retry>{localized(texts::try_again)}</Button>
                </EmptyState>
            }
            .into_any()
        } else {
            view! {
                <p class="secondary classification-note" role="status">
                    {localized(texts::loading)}
                </p>
            }
            .into_any()
        }
    }
}
