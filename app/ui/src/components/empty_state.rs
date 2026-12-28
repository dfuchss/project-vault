//! What a view shows when it has nothing to show.

use super::icon::Icon;
use leptos::prelude::*;
use leptos::text_prop::TextProp;

/// `children` can add an explanation and the button that ends the emptiness.
#[component]
pub fn EmptyState(
    icon: icondata::Icon,
    #[prop(into)] title: TextProp,
    #[prop(optional)] children: Option<Children>,
) -> impl IntoView {
    view! {
        <div class="empty-state">
            <Icon icon />
            <p class="empty-title">{move || title.get().to_string()}</p>
            {children.map(|children| children())}
        </div>
    }
}
