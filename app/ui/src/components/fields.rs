//! Input fields for text, dates and amounts of money.

use super::unique_id;
use crate::format;
use crate::i18n::{shell, transactions, use_language};
use leptos::prelude::*;
use leptos::text_prop::TextProp;
use vault_protocol::{CalendarDate, parse_amount, parse_date};

/// A field for free text. With `bare`, the label is only announced, not shown: for filter bars,
/// where the placeholder says enough.
#[component]
pub fn TextInput(
    #[prop(into)] label: TextProp,
    value: RwSignal<String>,
    #[prop(into, optional)] placeholder: Option<TextProp>,
    #[prop(optional)] bare: bool,
) -> impl IntoView {
    let id = unique_id("field");
    let placeholder = move || placeholder.as_ref().map(|text| text.get().to_string());
    view! {
        <div class="field">
            <FieldLabel label field=id.clone() bare />
            <input id=id type="text" autocomplete="off" placeholder=placeholder bind:value=value />
        </div>
    }
}

#[component]
fn FieldLabel(label: TextProp, field: String, bare: bool) -> impl IntoView {
    view! {
        <label for=field class:visually-hidden=bare>
            {move || label.get().to_string()}
        </label>
    }
}

/// A field for a date, typed as `dd.mm.yyyy` or ISO. The value is None while the text is empty or
/// no date.
#[component]
pub fn DateInput(
    #[prop(into)] label: TextProp,
    value: RwSignal<Option<CalendarDate>>,
    #[prop(optional)] bare: bool,
    /// Is set to whether the text is there but no date, which `value` cannot tell from empty.
    #[prop(optional)]
    mistyped: Option<RwSignal<bool>>,
) -> impl IntoView {
    let language = use_language();
    view! {
        <ParsedInput
            label
            value
            bare
            mistyped
            parse=parse_date
            write=format::date
            placeholder=TextProp::from(move || transactions::date_placeholder(language.get()))
            invalid=TextProp::from(move || shell::invalid_date(language.get()))
        />
    }
}

/// A field for an amount in cents, typed in German or English notation. The value is None while
/// the text is empty or no amount.
#[component]
pub fn AmountInput(
    #[prop(into)] label: TextProp,
    value: RwSignal<Option<i64>>,
    #[prop(into, optional)] placeholder: Option<TextProp>,
    #[prop(optional)] bare: bool,
) -> impl IntoView {
    let language = use_language();
    let write = |cents| {
        let text = format::money(cents);
        text.trim_end_matches(['€', '\u{a0}']).to_owned()
    };
    view! {
        <ParsedInput
            label
            value
            bare
            parse=parse_amount
            write
            placeholder=placeholder.unwrap_or_else(|| "0,00".into())
            invalid=TextProp::from(move || shell::invalid_amount(language.get()))
        />
    }
}

/// A text field whose text stands for a value. A mistake is pointed out when the user leaves the
/// field, not while typing.
#[component]
fn ParsedInput<T>(
    label: TextProp,
    value: RwSignal<Option<T>>,
    bare: bool,
    #[prop(optional_no_strip)] mistyped: Option<RwSignal<bool>>,
    parse: fn(&str) -> Option<T>,
    write: fn(T) -> String,
    placeholder: TextProp,
    invalid: TextProp,
) -> impl IntoView
where
    T: Copy + PartialEq + Send + Sync + 'static,
{
    let id = unique_id("field");
    let error_id = format!("{id}-error");
    let text = RwSignal::new(value.get_untracked().map_or_default(write));
    let wrong = RwSignal::new(false);
    // The value changed from outside, such as by a reset.
    Effect::new(move |_| {
        let value = value.get();
        if text.with_untracked(|text| parse(text)) != value {
            text.set(value.map_or_default(write));
            wrong.set(false);
        }
    });
    if let Some(mistyped) = mistyped {
        Effect::new(move |_| {
            let is_mistyped = value.get().is_none() && text.with(|text| !text.trim().is_empty());
            mistyped.set(is_mistyped);
        });
    }
    let read = move |typed: String| {
        value.set(parse(&typed));
        text.set(typed);
        wrong.set(false);
    };
    let check = move || {
        wrong.set(value.get_untracked().is_none() && text.with(|text| !text.trim().is_empty()));
    };
    let described_by = error_id.clone();
    view! {
        <div class="field">
            <FieldLabel label field=id.clone() bare />
            <input
                id=id
                type="text"
                autocomplete="off"
                class="tabular"
                placeholder=move || placeholder.get().to_string()
                prop:value=text
                aria-invalid=move || wrong.get().then_some("true")
                aria-describedby=move || wrong.get().then(|| described_by.clone())
                on:input=move |event| read(event_target_value(&event))
                on:change=move |_| check()
            />
            <Show when=move || wrong.get()>
                <span class="field-error" id=error_id.clone()>
                    {
                        let invalid = invalid.clone();
                        move || invalid.get().to_string()
                    }
                </span>
            </Show>
        </div>
    }
}
