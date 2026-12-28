//! A native modal `<dialog>`: the page behind is inert, Escape closes it and focus returns to
//! where it was. Tab and Shift+Tab cycle through the dialog's controls: a native dialog lets
//! focus leave it past the last control.

use super::unique_id;
use leptos::html;
use leptos::prelude::*;
use leptos::text_prop::TextProp;
use wasm_bindgen::JsCast;

/// The controls Tab can reach: not those taken out of the tab order (`tabindex="-1"`,
/// such as the entries of a menu).
const FOCUSABLE: &str = "a[href], button:not([disabled]):not([tabindex='-1']), \
     input:not([disabled]):not([type=hidden]):not([tabindex='-1']), \
     select:not([disabled]):not([tabindex='-1']), textarea:not([disabled]):not([tabindex='-1']), \
     summary, iframe, [tabindex]:not([tabindex='-1'])";

/// Shows `children` under `title` while `open` is true. `on_close` runs when the user closes the
/// dialog (Escape) and must set `open` to false. The field to type in first gets `autofocus`; put
/// the buttons into [`DialogActions`]. The content is made anew each time the dialog opens.
#[component]
pub fn Modal(
    #[prop(into)] open: Signal<bool>,
    on_close: impl Fn() + 'static,
    #[prop(into)] title: TextProp,
    /// More room, for lists and tables.
    #[prop(optional)]
    wide: bool,
    children: ChildrenFn,
) -> impl IntoView {
    let dialog = NodeRef::<html::Dialog>::new();
    let title_id = unique_id("dialog");
    let labelled_by = title_id.clone();
    // Runs after the content rendered, so `showModal` focuses its `autofocus` element.
    Effect::new(move |_| {
        let Some(element) = dialog.get() else {
            return;
        };
        match (open.get(), element.open()) {
            (true, false) => {
                if let Err(error) = element.show_modal() {
                    web_sys::console::error_1(&error);
                }
            }
            (false, true) => element.close(),
            _ => {}
        }
    });
    view! {
        <dialog
            class="dialog"
            class:wide=wide
            aria-labelledby=labelled_by
            node_ref=dialog
            on:close=move |_| {
                // The event comes late: by then the dialog can be open again, for something else.
                if dialog.get_untracked().is_none_or(|element| !element.open()) {
                    on_close();
                }
            }
            on:keydown=move |event| {
                // A control that used Tab itself has prevented the default.
                if event.key() == "Tab" && !event.default_prevented()
                    && let Some(element) = dialog.get_untracked()
                    && keep_focus_inside(&element, event.shift_key())
                {
                    event.prevent_default();
                }
            }
        >
            <h2 id=title_id>{move || title.get().to_string()}</h2>
            <Show when=move || open.get()>{children()}</Show>
        </dialog>
    }
}

/// The buttons at the end of a dialog, the main one last.
#[component]
pub fn DialogActions(children: Children) -> impl IntoView {
    view! { <div class="dialog-actions">{children()}</div> }
}

/// Moves the focus to the next control of `dialog` (or, `backwards`, the previous one), around
/// the ends; true if it did, so the browser must not move it as well. Always, not just at the
/// ends: Safari skips buttons on Tab unless the user turned that on, so from the last field it
/// would leave the dialog.
fn keep_focus_inside(dialog: &web_sys::HtmlDialogElement, backwards: bool) -> bool {
    let Ok(found) = dialog.query_selector_all(FOCUSABLE) else {
        return false;
    };
    let controls: Vec<web_sys::HtmlElement> = (0..found.length())
        .filter_map(|index| found.item(index)?.dyn_into::<web_sys::HtmlElement>().ok())
        // Hidden ones (display: none) have no offset parent.
        .filter(|control| control.offset_parent().is_some())
        .collect();
    let active = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.active_element());
    let current = active.and_then(|active| {
        controls
            .iter()
            .position(|control| control.unchecked_ref::<web_sys::Element>() == &active)
    });
    let radios: Vec<Radio> = controls.iter().map(radio).collect();
    let stops = tab_stops(&radios);
    let current = current.map(|index| stop_position(&radios, &stops, index));
    let Some(target) = wrap_target(stops.len(), current, backwards) else {
        return false;
    };
    controls[stops[target]].focus().is_ok()
}

/// A radio button's group (its name) and whether it is checked; None for other controls and
/// radio buttons without a name (each a group of its own).
type Radio = Option<(String, bool)>;

fn radio(control: &web_sys::HtmlElement) -> Radio {
    control
        .dyn_ref::<web_sys::HtmlInputElement>()
        .filter(|input| input.type_() == "radio" && !input.name().is_empty())
        .map(|input| (input.name(), input.checked()))
}

/// The indices of the controls Tab stops at: all but radio buttons, of which a group is one
/// stop, its checked button or, while none is checked, its first one (as browsers do).
fn tab_stops(radios: &[Radio]) -> Vec<usize> {
    (0..radios.len())
        .filter(|&index| match &radios[index] {
            None | Some((_, true)) => true,
            Some((name, false)) => {
                !radios
                    .iter()
                    .flatten()
                    .any(|(other, checked)| other == name && *checked)
                    && radios[..index]
                        .iter()
                        .flatten()
                        .all(|(other, _)| other != name)
            }
        })
        .collect()
}

/// Where among the stops the control at `index` is: a radio button counts as its group's stop.
fn stop_position(radios: &[Radio], stops: &[usize], index: usize) -> usize {
    let group = radios[index].as_ref().map(|(name, _)| name);
    stops
        .iter()
        .position(|&stop| {
            stop == index
                || (group.is_some() && radios[stop].as_ref().map(|(name, _)| name) == group)
        })
        .unwrap_or_default()
}

/// Where Tab goes among `count` controls with focus on `current` (None: not on one of them):
/// the next one (or, `backwards`, the previous one), around the ends. None: no controls.
fn wrap_target(count: usize, current: Option<usize>, backwards: bool) -> Option<usize> {
    let last = count.checked_sub(1)?;
    Some(match (current, backwards) {
        (None | Some(0), true) => last,
        (Some(index), true) => index - 1,
        (Some(index), false) if index < last => index + 1,
        (_, false) => 0,
    })
}

#[cfg(test)]
mod tests {
    use super::{Radio, stop_position, tab_stops, wrap_target};

    #[test]
    fn a_group_of_radio_buttons_is_one_tab_stop() {
        let radio = |name: &str, checked| Some((name.to_owned(), checked));
        // A field, a group with the second checked, a group with none checked, a button.
        let radios: [Radio; 6] = [
            None,
            radio("key", false),
            radio("key", true),
            radio("scope", false),
            radio("scope", false),
            None,
        ];
        let stops = tab_stops(&radios);
        assert_eq!(stops, [0, 2, 3, 5]);
        // Focus on a button of a group counts as on the group's stop.
        assert_eq!(stop_position(&radios, &stops, 1), 1);
        assert_eq!(stop_position(&radios, &stops, 4), 2);
        assert_eq!(stop_position(&radios, &stops, 5), 3);
    }

    #[test]
    fn tab_wraps_around_the_ends_of_a_dialog() {
        assert_eq!(wrap_target(3, Some(2), false), Some(0));
        assert_eq!(wrap_target(3, Some(0), true), Some(2));
        assert_eq!(wrap_target(1, Some(0), false), Some(0));
        // In the middle too: Safari would skip the buttons and leave the dialog.
        assert_eq!(wrap_target(3, Some(1), false), Some(2));
        assert_eq!(wrap_target(3, Some(1), true), Some(0));
        // Focus outside the controls comes back in.
        assert_eq!(wrap_target(3, None, false), Some(0));
        assert_eq!(wrap_target(3, None, true), Some(2));
        assert_eq!(wrap_target(0, None, false), None);
    }
}
