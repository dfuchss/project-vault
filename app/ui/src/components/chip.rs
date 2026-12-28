//! Small labels inside a text or a row.

use leptos::prelude::*;

/// A pill for a value such as a category or an owner; `color` (a CSS colour) adds its dot.
/// `dashed` marks one that is only a proposal.
#[component]
pub fn Chip(
    #[prop(optional, into)] color: Option<String>,
    #[prop(optional)] dashed: bool,
    children: Children,
) -> impl IntoView {
    view! {
        <span class="chip" class:dashed=dashed>
            {color.map(|color| view! { <Dot color /> })}
            <span class="ellipsis">{children()}</span>
        </span>
    }
}

/// The dot of a colour-coded value, always beside its name.
#[component]
pub fn Dot(#[prop(into)] color: String) -> impl IntoView {
    view! { <span class="dot" style:background-color=color aria-hidden="true" /> }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BadgeKind {
    #[default]
    Neutral,
    Accent,
    Success,
    Danger,
}

/// A count or a state, such as "3" or "missing".
#[component]
pub fn Badge(#[prop(optional)] kind: BadgeKind, children: Children) -> impl IntoView {
    let class = match kind {
        BadgeKind::Neutral => "badge",
        BadgeKind::Accent => "badge accent",
        BadgeKind::Success => "badge success",
        BadgeKind::Danger => "badge danger",
    };
    view! { <span class=class>{children()}</span> }
}
