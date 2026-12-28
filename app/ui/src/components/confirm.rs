//! The question before something that cannot be undone, or that needs the user's consent.

use super::button::{Button, ButtonKind};
use super::dialog::{DialogActions, Modal};
use super::submission::{Submission, SubmissionError};
use crate::i18n::common;
use crate::state::localized;
use leptos::prelude::*;
use leptos::text_prop::TextProp;

/// Asks `body` while `open`. `on_confirm` runs the command with the [`Submission`] it gets and
/// then sets `open` to false; `on_close` does so when the user cancels. Cancel has the focus.
#[component]
pub fn ConfirmDialog(
    #[prop(into)] open: Signal<bool>,
    #[prop(into)] on_close: Callback<()>,
    #[prop(into)] title: TextProp,
    /// Blank lines separate paragraphs.
    #[prop(into)]
    body: TextProp,
    /// The text of the button that confirms.
    #[prop(into)]
    confirm: TextProp,
    #[prop(default = ButtonKind::Danger)] kind: ButtonKind,
    #[prop(into)] on_confirm: Callback<Submission>,
) -> impl IntoView {
    view! {
        <Modal open on_close=move || on_close.run(()) title>
            <ConfirmContent
                on_close
                body=body.clone()
                confirm=confirm.clone()
                kind
                on_confirm
            />
        </Modal>
    }
}

#[component]
fn ConfirmContent(
    on_close: Callback<()>,
    body: TextProp,
    confirm: TextProp,
    kind: ButtonKind,
    on_confirm: Callback<Submission>,
) -> impl IntoView {
    let submission = Submission::new();
    view! {
        <p class="confirm-body">{move || body.get().to_string()}</p>
        <SubmissionError submission />
        <DialogActions>
            <Button on_click=move || on_close.run(())>{localized(common::cancel)}</Button>
            <Button kind disabled=submission.busy on_click=move || on_confirm.run(submission)>
                {move || confirm.get().to_string()}
            </Button>
        </DialogActions>
    }
}
