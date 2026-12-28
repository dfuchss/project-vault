//! Notices in the corner of the window, newest at the bottom. Confirmations go away by
//! themselves, errors stay until dismissed. A toast may carry one action, such as Undo.

use super::button::IconButton;
use super::icon::Icon;
use crate::i18n::{common, shell, use_language};
use leptos::prelude::*;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Error,
}

/// The button of a toast. It also dismisses the toast.
#[derive(Clone)]
pub struct ToastAction {
    label: String,
    run: Callback<()>,
}

#[derive(Clone)]
struct Toast {
    id: u64,
    kind: ToastKind,
    text: String,
    action: Option<ToastAction>,
}

/// At most this many show; older confirmations make room first, then older errors.
const MAX_TOASTS: usize = 4;
const SHOWN_FOR: Duration = Duration::from_secs(5);
/// Longer with an action, which takes time to decide on.
const SHOWN_WITH_ACTION: Duration = Duration::from_secs(12);

/// The toasts of the window; `expect_context::<Toasts>()` in a component.
#[derive(Clone, Copy)]
pub struct Toasts {
    toasts: RwSignal<Vec<Toast>>,
    next_id: StoredValue<u64>,
}

impl Toasts {
    pub fn provide() -> Self {
        let toasts = Self {
            toasts: RwSignal::new(Vec::new()),
            next_id: StoredValue::new(0),
        };
        provide_context(toasts);
        toasts
    }

    pub fn info(self, text: impl Into<String>) {
        self.show(ToastKind::Info, text.into(), None);
    }

    pub fn success(self, text: impl Into<String>) {
        self.show(ToastKind::Success, text.into(), None);
    }

    pub fn error(self, text: impl Into<String>) {
        self.show(ToastKind::Error, text.into(), None);
    }

    /// Confirms something that `run` takes back, behind a button called `label`.
    pub fn undoable(
        self,
        text: impl Into<String>,
        label: impl Into<String>,
        run: impl Fn() + Send + Sync + 'static,
    ) {
        let action = ToastAction {
            label: label.into(),
            run: Callback::new(move |()| run()),
        };
        self.show(ToastKind::Success, text.into(), Some(action));
    }

    fn show(self, kind: ToastKind, text: String, action: Option<ToastAction>) {
        let id = self.next_id.get_value();
        self.next_id.set_value(id + 1);
        if kind != ToastKind::Error {
            let shown_for = if action.is_some() {
                SHOWN_WITH_ACTION
            } else {
                SHOWN_FOR
            };
            set_timeout(move || self.dismiss(id), shown_for);
        }
        let toast = Toast {
            id,
            kind,
            text,
            action,
        };
        self.toasts.update(|toasts| push(toasts, toast));
    }

    fn dismiss(self, id: u64) {
        self.toasts
            .update(|toasts| toasts.retain(|toast| toast.id != id));
    }
}

/// Adds `toast`. An error that is already shown is not repeated.
fn push(toasts: &mut Vec<Toast>, toast: Toast) {
    if toast.kind == ToastKind::Error {
        toasts.retain(|shown| shown.kind != ToastKind::Error || shown.text != toast.text);
    }
    if toasts.len() == MAX_TOASTS {
        let oldest = toasts
            .iter()
            .position(|shown| shown.kind != ToastKind::Error)
            .unwrap_or(0);
        toasts.remove(oldest);
    }
    toasts.push(toast);
}

/// Shows the [`Toasts`] of the context; once per window.
#[component]
pub fn ToastStack() -> impl IntoView {
    let toasts = expect_context::<Toasts>();
    let language = use_language();
    view! {
        <div
            class="toasts"
            role="region"
            aria-live="polite"
            aria-label=move || shell::notifications(language.get())
        >
            <For
                each=move || toasts.toasts.get()
                key=|toast| toast.id
                children=move |toast| view! { <ToastView toast /> }
            />
        </div>
    }
}

#[component]
fn ToastView(toast: Toast) -> impl IntoView {
    let toasts = expect_context::<Toasts>();
    let language = use_language();
    let id = toast.id;
    let (class, icon, role) = match toast.kind {
        ToastKind::Info => ("toast info", icondata::LuInfo, "status"),
        ToastKind::Success => ("toast success", icondata::LuCircleCheck, "status"),
        ToastKind::Error => ("toast error", icondata::LuCircleAlert, "alert"),
    };
    let action = toast.action.map(|ToastAction { label, run }| {
        let act = move |_| {
            toasts.dismiss(id);
            run.run(());
        };
        view! {
            <button type="button" class="toast-action" on:click=act>
                {label}
            </button>
        }
    });
    view! {
        <div class=class role=role>
            <Icon icon />
            <span class="toast-text">{toast.text}</span>
            {action}
            <IconButton
                icon=icondata::LuX
                label=move || common::dismiss(language.get())
                on_click=move || toasts.dismiss(id)
            />
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toast(id: u64, kind: ToastKind, text: &str) -> Toast {
        Toast {
            id,
            kind,
            text: text.to_owned(),
            action: None,
        }
    }

    fn ids(toasts: &[Toast]) -> Vec<u64> {
        toasts.iter().map(|toast| toast.id).collect()
    }

    #[test]
    fn a_full_stack_drops_confirmations_before_errors() {
        let mut toasts = Vec::new();
        push(&mut toasts, toast(0, ToastKind::Error, "a"));
        for id in 1..=4 {
            push(&mut toasts, toast(id, ToastKind::Success, "saved"));
        }
        assert_eq!(ids(&toasts), [0, 2, 3, 4]);
    }

    #[test]
    fn a_repeated_error_shows_once() {
        let mut toasts = Vec::new();
        push(&mut toasts, toast(0, ToastKind::Error, "a"));
        push(&mut toasts, toast(1, ToastKind::Error, "b"));
        push(&mut toasts, toast(2, ToastKind::Error, "a"));
        assert_eq!(ids(&toasts), [1, 2]);
    }
}
