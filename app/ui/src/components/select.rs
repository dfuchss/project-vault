//! The select pill: shows a value and opens a [`Menu`] to change it.

use super::chip::Dot;
use super::icon::Icon;
use super::menu::{Menu, MenuDivider, MenuItem};
use leptos::html;
use leptos::prelude::*;
use leptos::text_prop::TextProp;

/// A value to choose, with its name and the dot of a colour-coded one.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice<T> {
    pub value: T,
    pub label: String,
    pub color: Option<String>,
}

impl<T> Choice<T> {
    pub fn new(value: T, label: impl Into<String>) -> Self {
        Self {
            value,
            label: label.into(),
            color: None,
        }
    }

    #[must_use]
    pub fn with_color(mut self, color: impl Into<String>) -> Self {
        self.color = Some(color.into());
        self
    }
}

/// `label` names the field; it is shown dimmed before the value unless `bare`. `active` tints the
/// pill: a filter that narrows the view. `extra` adds entries below the values, such as "Manage
/// categories…". With `group`, a line separates neighbours of different groups.
#[component]
pub fn SelectPill<T>(
    #[prop(into)] label: TextProp,
    #[prop(into)] choices: Signal<Vec<Choice<T>>>,
    /// The current value; None, or a value that is no choice, shows the `placeholder`.
    #[prop(into)]
    value: Signal<Option<T>>,
    on_select: impl Fn(T) + Send + Sync + 'static,
    #[prop(into, optional)] placeholder: Option<TextProp>,
    #[prop(into, optional)] active: Signal<bool>,
    #[prop(optional)] bare: bool,
    #[prop(optional)] group: Option<fn(&T) -> u8>,
    #[prop(optional)] extra: Option<ChildrenFn>,
) -> impl IntoView
where
    T: Clone + PartialEq + Send + Sync + 'static,
{
    let open = RwSignal::new(false);
    let button = NodeRef::<html::Button>::new();
    let current = Memo::new(move |_| {
        let value = value.get()?;
        choices.with(|all| all.iter().find(|choice| choice.value == value).cloned())
    });
    let text = move || {
        current.with(|current| match (current, &placeholder) {
            (Some(choice), _) => choice.label.clone(),
            (None, Some(text)) => text.get().to_string(),
            (None, None) => "—".to_owned(),
        })
    };
    let color = move || current.with(|current| current.as_ref()?.color.clone());
    let on_select = StoredValue::new(on_select);
    let entries = move || entries(choices, value, group, on_select);
    view! {
        <Pill
            open
            button
            popup="menu"
            label=label.clone()
            bare
            active
            text=Signal::derive(text)
            color=Signal::derive(color)
        />
        <Menu open button label>
            {entries}
            {extra
                .clone()
                .map(|extra| {
                    view! {
                        <MenuDivider />
                        {extra()}
                    }
                })}
        </Menu>
    }
}

/// The button of a value that `popup` (an `aria-haspopup` value) changes.
#[component]
pub(super) fn Pill(
    open: RwSignal<bool>,
    button: NodeRef<html::Button>,
    popup: &'static str,
    label: TextProp,
    bare: bool,
    active: Signal<bool>,
    text: Signal<String>,
    color: Signal<Option<String>>,
) -> impl IntoView {
    view! {
        <button
            type="button"
            class="select-pill"
            class:active=active
            aria-haspopup=popup
            aria-expanded=move || open.get().to_string()
            node_ref=button
            on:click=move |_| open.update(|open| *open = !*open)
            on:keydown=move |event| {
                if matches!(event.key().as_str(), "ArrowDown" | "ArrowUp") {
                    event.prevent_default();
                    open.set(true);
                }
            }
        >
            {move || color.get().map(|color| view! { <Dot color /> })}
            <span class="pill-prefix" class:visually-hidden=bare>
                {move || label.get().to_string()}
            </span>
            <span class="ellipsis">{text}</span>
            <Icon icon=icondata::LuChevronDown />
        </button>
    }
}

fn entries<T>(
    choices: Signal<Vec<Choice<T>>>,
    value: Signal<Option<T>>,
    group: Option<fn(&T) -> u8>,
    on_select: StoredValue<impl Fn(T) + Send + Sync + 'static>,
) -> impl IntoView
where
    T: Clone + PartialEq + Send + Sync + 'static,
{
    let mut last_group = None;
    choices
        .get()
        .into_iter()
        .map(|choice| {
            let own_group = group.map(|group| group(&choice.value));
            let is_divided = last_group.is_some() && last_group != own_group;
            last_group = own_group;
            let own = choice.value.clone();
            let checked = Signal::derive(move || value.with(|value| value.as_ref() == Some(&own)));
            let picked = choice.value;
            view! {
                {is_divided.then(|| view! { <MenuDivider /> })}
                <MenuItem
                    checked
                    color=choice.color
                    on_select=move || on_select.with_value(|select| select(picked.clone()))
                >
                    {choice.label}
                </MenuItem>
            }
        })
        .collect_view()
}
