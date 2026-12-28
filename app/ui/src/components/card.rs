//! The raised panel everything sits on.

use leptos::prelude::*;

/// A panel; `class` adds a class for its place in a layout.
#[component]
pub fn Card(#[prop(optional)] class: &'static str, children: Children) -> impl IntoView {
    view! { <section class=format!("card {class}")>{children()}</section> }
}
