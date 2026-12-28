//! Buttons with a text or with an icon only.

use super::icon::Icon;
use leptos::prelude::*;
use leptos::text_prop::TextProp;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ButtonKind {
    /// The one main action of a view.
    Primary,
    #[default]
    Secondary,
    /// Deletes something.
    Danger,
    /// Without a frame, for actions beside a text.
    Quiet,
}

impl ButtonKind {
    const fn class(self) -> &'static str {
        match self {
            Self::Primary => "button primary",
            Self::Secondary => "button",
            Self::Danger => "button danger",
            Self::Quiet => "button quiet",
        }
    }
}

#[component]
pub fn Button(
    #[prop(optional)] kind: ButtonKind,
    #[prop(into, optional)] disabled: Signal<bool>,
    on_click: impl Fn() + 'static,
    children: Children,
) -> impl IntoView {
    view! {
        <button type="button" class=kind.class() disabled=disabled on:click=move |_| on_click()>
            {children()}
        </button>
    }
}

/// A square button that shows only `icon`; `label` is its name and its tooltip.
#[component]
pub fn IconButton(
    #[prop(into)] icon: Signal<icondata::Icon>,
    #[prop(into)] label: TextProp,
    #[prop(into, optional)] disabled: Signal<bool>,
    on_click: impl Fn() + 'static,
) -> impl IntoView {
    let tooltip = label.clone();
    view! {
        <button
            type="button"
            class="icon-button"
            aria-label=move || label.get().to_string()
            data-tooltip=move || tooltip.get().to_string()
            disabled=disabled
            on:click=move |_| on_click()
        >
            <Icon icon />
        </button>
    }
}
