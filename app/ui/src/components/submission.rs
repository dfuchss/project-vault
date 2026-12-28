//! A command sent from a dialog. Its error is shown inside the dialog, as the toasts lie behind it.

use crate::api::CallError;
use crate::i18n::{errors, use_language};
use crate::state::Shell;
use leptos::prelude::*;
use leptos::task::spawn_local;
use std::future::Future;

/// Create it in the content of the dialog, so that each opening starts without the last error.
#[derive(Clone, Copy)]
pub struct Submission {
    /// For the main button of the dialog.
    pub busy: RwSignal<bool>,
    error: RwSignal<Option<CallError>>,
    shell: Shell,
}

impl Submission {
    pub fn new() -> Self {
        Self {
            busy: RwSignal::new(false),
            error: RwSignal::new(None),
            shell: expect_context(),
        }
    }

    /// Runs `call` and then `done` with its value, or shows the error. Does nothing while an
    /// earlier call runs.
    pub fn run<T: 'static>(
        self,
        call: impl Future<Output = Result<T, CallError>> + 'static,
        done: impl FnOnce(T) + 'static,
    ) {
        if self.busy.get_untracked() {
            return;
        }
        self.busy.set(true);
        self.error.set(None);
        spawn_local(async move {
            let result = call.await;
            self.busy.set(false);
            match result {
                Ok(value) => done(value),
                // The user may have closed the dialog meanwhile.
                Err(error) => {
                    if let Some(Some(error)) = self.error.try_set(Some(error)) {
                        self.shell.report(Err::<(), _>(error));
                    }
                }
            }
        });
    }
}

impl Default for Submission {
    fn default() -> Self {
        Self::new()
    }
}

/// Why the command failed, once it did.
#[component]
pub fn SubmissionError(submission: Submission) -> impl IntoView {
    let language = use_language();
    let text = move || {
        let error = submission.error.get()?;
        Some(errors::call_error(language.get(), &error))
    };
    view! {
        <div role="alert" class="submission-error">
            {move || text().map(|text| view! { <p class="form-error">{text}</p> })}
        </div>
    }
}

/// The fields of a dialog: Enter in one of them does what the main button does.
#[component]
pub fn DialogForm(on_submit: impl Fn() + 'static, children: Children) -> impl IntoView {
    view! {
        <form
            class="dialog-form"
            novalidate
            on:submit=move |event| {
                event.prevent_default();
                on_submit();
            }
        >
            {children()}
            // Browsers submit with Enter only if there is a button for it, in Safari a rendered one.
            <button type="submit" class="visually-hidden" tabindex="-1" aria-hidden="true" />
        </form>
    }
}
