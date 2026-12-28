//! A choice among the colours that mark profiles and categories.

use super::unique_id;
use crate::i18n::use_language;
use leptos::prelude::*;
use leptos::text_prop::TextProp;

/// The colours on offer, with their English and German names.
const PALETTE: [(&str, &str, &str); 8] = [
    ("#15616D", "Teal", "Petrol"),
    ("#E4572E", "Orange", "Orange"),
    ("#4C8BF5", "Blue", "Blau"),
    ("#2E7D53", "Green", "Grün"),
    ("#B5179E", "Magenta", "Magenta"),
    ("#F2A900", "Yellow", "Gelb"),
    ("#5A4FCF", "Violet", "Violett"),
    ("#0F8B8D", "Turquoise", "Türkis"),
];

/// The colour of something new.
pub const DEFAULT_COLOR: &str = PALETTE[0].0;

/// Swatches that behave as radio buttons. `value` is `#RRGGBB`; a colour that is not in the
/// palette is offered, too, as long as the picker is open.
#[component]
pub fn ColorPicker(#[prop(into)] label: TextProp, value: RwSignal<String>) -> impl IntoView {
    let language = use_language();
    let group = unique_id("color");
    let current = value.get_untracked();
    let is_known = PALETTE
        .iter()
        .any(|(color, ..)| color.eq_ignore_ascii_case(&current));
    let swatches = PALETTE
        .iter()
        .map(|&(color, english, german)| (color.to_owned(), Some((english, german))))
        .chain((!is_known).then_some((current, None)))
        .map(|(color, names)| {
            let own = color.clone();
            let chosen = color.clone();
            let code = color.clone();
            view! {
                <label class="swatch">
                    <input
                        type="radio"
                        name=group.clone()
                        prop:checked=move || {
                            value.with(|value| value.eq_ignore_ascii_case(&own))
                        }
                        on:change=move |_| value.set(chosen.clone())
                    />
                    <span class="swatch-color" style:background-color=color />
                    <span class="visually-hidden">
                        {move || match names {
                            Some((english, german)) => {
                                language.get().pick(english, german).to_owned()
                            }
                            None => code.clone(),
                        }}
                    </span>
                </label>
            }
        })
        .collect_view();
    let caption = label.clone();
    view! {
        <div class="field">
            <span class="field-caption" aria-hidden="true">
                {move || caption.get().to_string()}
            </span>
            <div class="swatches" role="radiogroup" aria-label=move || label.get().to_string()>
                {swatches}
            </div>
        </div>
    }
}
