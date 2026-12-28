//! A choice between a few values that are all visible, such as tabs or a mode.

use super::unique_id;
use leptos::prelude::*;
use leptos::text_prop::TextProp;

/// Radio buttons in disguise, so the arrow keys work as everywhere.
#[component]
pub fn Segmented<T>(
    /// What is chosen here, for screen readers.
    #[prop(into)]
    label: TextProp,
    options: Vec<(T, TextProp)>,
    value: RwSignal<T>,
) -> impl IntoView
where
    T: Clone + PartialEq + Send + Sync + 'static,
{
    let group = unique_id("segmented");
    let segments = options
        .into_iter()
        .map(|(option, text)| {
            let chosen = option.clone();
            view! {
                <label class="segment">
                    <input
                        type="radio"
                        name=group.clone()
                        prop:checked=move || value.with(|value| *value == option)
                        on:change=move |_| value.set(chosen.clone())
                    />
                    <span>{move || text.get().to_string()}</span>
                </label>
            }
        })
        .collect_view();
    view! {
        <div class="segmented" role="radiogroup" aria-label=move || label.get().to_string()>
            {segments}
        </div>
    }
}
