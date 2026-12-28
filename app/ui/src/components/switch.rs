//! An on/off switch that takes effect at once.

use leptos::prelude::*;
use leptos::text_prop::TextProp;

/// `label` names the switch for screen readers; show the name beside it. `on_change` gets the
/// new state; the switch follows `checked`.
#[component]
pub fn Switch(
    #[prop(into)] label: TextProp,
    #[prop(into)] checked: Signal<bool>,
    #[prop(into, optional)] disabled: Signal<bool>,
    on_change: impl Fn(bool) + 'static,
) -> impl IntoView {
    view! {
        <span class="switch">
            <input
                type="checkbox"
                role="switch"
                aria-label=move || label.get().to_string()
                prop:checked=checked
                disabled=disabled
                on:change=move |event| on_change(event_target_checked(&event))
            />
            <span class="switch-track" aria-hidden="true" />
        </span>
    }
}
