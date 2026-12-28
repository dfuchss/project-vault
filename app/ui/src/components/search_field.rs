//! The search field above a list.

use super::button::IconButton;
use super::icon::Icon;
use crate::i18n::{shell, use_language};
use leptos::html;
use leptos::prelude::*;
use leptos::text_prop::TextProp;

/// `label` says what is searched; it is also the placeholder.
#[component]
pub fn SearchField(#[prop(into)] label: TextProp, value: RwSignal<String>) -> impl IntoView {
    let language = use_language();
    let input = NodeRef::<html::Input>::new();
    let placeholder = label.clone();
    let clear = move || {
        value.set(String::new());
        if let Some(input) = input.get_untracked() {
            let _ = input.focus();
        }
    };
    view! {
        <div class="search-field">
            <Icon icon=icondata::LuSearch />
            <input
                type="text"
                role="searchbox"
                autocomplete="off"
                aria-label=move || label.get().to_string()
                placeholder=move || placeholder.get().to_string()
                node_ref=input
                bind:value=value
            />
            <Show when=move || value.with(|text| !text.is_empty())>
                <IconButton
                    icon=icondata::LuX
                    label=move || shell::clear_search(language.get())
                    on_click=clear
                />
            </Show>
        </div>
    }
}
