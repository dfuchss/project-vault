//! A hint the user can close for good.

use super::button::IconButton;
use crate::i18n::{common, use_language};
use leptos::prelude::*;
use leptos::text_prop::TextProp;

#[component]
pub fn Callout(
    #[prop(into)] title: TextProp,
    on_dismiss: impl Fn() + 'static,
    children: Children,
) -> impl IntoView {
    let language = use_language();
    view! {
        <aside class="callout">
            <div class="callout-head">
                <strong>{move || title.get().to_string()}</strong>
                <IconButton
                    icon=icondata::LuX
                    label=move || common::dismiss(language.get())
                    on_click=on_dismiss
                />
            </div>
            {children()}
        </aside>
    }
}
