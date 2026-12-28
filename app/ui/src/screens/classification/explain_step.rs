//! The building blocks of an explanation: a step with its finding, and the tables of its details.

use crate::components::icon::Icon;
use crate::format;
use crate::i18n::Language;
use crate::state::localized;
use leptos::prelude::*;
use wasm_bindgen::JsCast;

/// Which steps show their details. Stays as the user left it from one explanation to the next.
#[derive(Clone, Copy)]
pub(super) struct OpenSteps {
    pub sign: RwSignal<bool>,
    pub rules: RwSignal<bool>,
    pub statistical: RwSignal<bool>,
    pub embedding: RwSignal<bool>,
    pub merge: RwSignal<bool>,
}

impl OpenSteps {
    /// The rules are open: those that matched and lost are usually the answer.
    pub(super) fn new() -> Self {
        Self {
            sign: RwSignal::new(false),
            rules: RwSignal::new(true),
            statistical: RwSignal::new(false),
            embedding: RwSignal::new(false),
            merge: RwSignal::new(false),
        }
    }
}

/// One step: its `finding` is always visible, the children are the details on demand.
#[component]
pub(super) fn Step(
    title: fn(Language) -> &'static str,
    open: RwSignal<bool>,
    #[prop(into)] finding: AnyView,
    children: Children,
) -> impl IntoView {
    view! {
        <details
            class="card explain-step"
            prop:open=open
            on:toggle=move |event| {
                let details = event
                    .current_target()
                    .and_then(|target| target.dyn_into::<web_sys::Element>().ok());
                if let Some(details) = details {
                    open.set(details.has_attribute("open"));
                }
            }
        >
            <summary>
                <span class="step-text">
                    <h3>{localized(title)}</h3>
                    <span class="step-finding">{finding}</span>
                </span>
                <Icon icon=icondata::LuChevronDown />
            </summary>
            <div class="step-details">{children()}</div>
        </details>
    }
}

/// A step that has nothing but its finding.
#[component]
pub(super) fn PlainStep(
    title: fn(Language) -> &'static str,
    finding: fn(Language) -> &'static str,
) -> impl IntoView {
    view! {
        <section class="card explain-step plain">
            <h3>{localized(title)}</h3>
            <p class="step-finding">{localized(finding)}</p>
        </section>
    }
}

/// The heading of a column; numbers are right-aligned.
#[component]
pub(super) fn Column(
    title: fn(Language) -> &'static str,
    #[prop(optional)] number: bool,
) -> impl IntoView {
    view! {
        <th scope="col" class:number=number>
            {localized(title)}
        </th>
    }
}

/// A bar that shows `fraction` of its cell. The number is in a cell beside it.
#[component]
pub(super) fn Bar(fraction: f64, #[prop(optional)] negative: bool) -> impl IntoView {
    let width = format!("{:.1}%", fraction.clamp(0.0, 1.0) * 100.0);
    view! {
        <span class="explain-bar" class:negative=negative aria-hidden="true">
            <span style:width=width />
        </span>
    }
}

/// With a plus, so that a column of contributions is easy to read.
pub(super) fn signed(value: f64, decimals: usize) -> String {
    let text = format::decimal(value, decimals);
    let is_zero = text.chars().all(|digit| matches!(digit, '0' | ','));
    if value > 0.0 && !is_zero {
        format!("+{text}")
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::signed;

    #[test]
    fn contributions_carry_their_sign() {
        assert_eq!(signed(0.5, 3), "+0,500");
        assert_eq!(signed(-0.5, 3), "-0,500");
        assert_eq!(signed(0.0001, 3), "0,000");
    }
}
