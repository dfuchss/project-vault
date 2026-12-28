//! The icons of the UI. Every icon sits next to a text or inside a control with a label of its
//! own, so it is decoration and hidden from assistive technology.

use leptos::prelude::*;

/// `icon` (such as `icondata::LuX`) in the size of the text around it.
#[component]
pub fn Icon(#[prop(into)] icon: Signal<icondata::Icon>) -> impl IntoView {
    view! { <leptos_icons::Icon icon=icon attr:aria-hidden="true" attr:class="icon" /> }
}
