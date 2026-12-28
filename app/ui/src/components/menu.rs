//! The popup menu: it opens beside its button, stays inside the window and scrolls when it is
//! long. Arrow keys, Home, End and the first letter move between the entries, Enter picks one,
//! Escape and Tab close it and give the focus back to the button.

use super::chip::Dot;
use super::icon::Icon;
use super::placement::{Area, place_menu, window_size};
use leptos::context::Provider;
use leptos::html;
use leptos::prelude::*;
use leptos::text_prop::TextProp;
use wasm_bindgen::JsCast;
use web_sys::{EventTarget, HtmlElement, KeyboardEvent, Node};

const GAP: f64 = 6.0;
const ENTRIES: &str = "[role^=menuitem]:not(:disabled)";

/// An open menu, for its entries.
#[derive(Clone, Copy)]
pub(super) struct OpenMenu {
    pub(super) open: RwSignal<bool>,
    pub(super) button: NodeRef<html::Button>,
}

impl OpenMenu {
    pub(super) fn close(self) {
        if let Some(button) = self.button.get_untracked() {
            let _ = button.focus();
        }
        self.open.set(false);
    }
}

/// A menu of [`MenuItem`]s, shown while `open`. `button` opens it: give that button
/// `aria-haspopup="menu"` and `aria-expanded`. For choosing a value, use
/// [`SelectPill`](super::select::SelectPill).
#[component]
pub fn Menu(
    open: RwSignal<bool>,
    button: NodeRef<html::Button>,
    #[prop(into)] label: TextProp,
    children: ChildrenFn,
) -> impl IntoView {
    let label = StoredValue::new(label);
    let children = StoredValue::new(children);
    view! {
        // Not `provide_context`: that would also reach the menus beside this one.
        <Provider value=OpenMenu { open, button }>
            <Show when=move || open.get()>
                <Panel label=label.get_value()>{children.with_value(|children| children())}</Panel>
            </Show>
        </Provider>
    }
}

#[component]
fn Panel(label: TextProp, children: Children) -> impl IntoView {
    let menu = expect_context::<OpenMenu>();
    let panel = NodeRef::<html::Div>::new();
    Effect::new(move |_| {
        if let (Some(panel), Some(button)) = (panel.get(), menu.button.get_untracked()) {
            place(&panel, &button);
            focus_first(&panel);
        }
    });
    close_on_moving_on(menu, panel);
    view! {
        <div
            class="menu"
            role="menu"
            tabindex="-1"
            aria-label=move || label.get().to_string()
            node_ref=panel
            on:keydown=move |event| {
                if let Some(panel) = panel.get_untracked() {
                    handle_key(&event, &panel, menu);
                }
            }
        >
            {children()}
        </div>
    }
}

/// A press outside, a scroll of the page behind or a resize closes the menu, which would no
/// longer sit at its button.
pub(super) fn close_on_moving_on(menu: OpenMenu, panel: NodeRef<html::Div>) {
    let outside = move |target: Option<EventTarget>| {
        let node = target.and_then(|target| target.dyn_into::<Node>().ok());
        let inside_panel = panel
            .get_untracked()
            .is_some_and(|panel| panel.contains(node.as_ref()));
        // A press on the button closes the menu there.
        let inside_button = menu
            .button
            .get_untracked()
            .is_some_and(|button| button.contains(node.as_ref()));
        !inside_panel && !inside_button
    };
    let press = window_event_listener(leptos::ev::pointerdown, move |event| {
        if outside(event.target()) {
            menu.open.set(false);
        }
    });
    let wheel = window_event_listener(leptos::ev::wheel, move |event| {
        if outside(event.target()) {
            menu.open.set(false);
        }
    });
    let resize = window_event_listener(leptos::ev::resize, move |_| menu.open.set(false));
    on_cleanup(move || {
        press.remove();
        wheel.remove();
        resize.remove();
    });
}

pub(super) fn place(panel: &HtmlElement, button: &HtmlElement) {
    let Some(window) = window_size() else {
        return;
    };
    let size = Area::of(panel);
    let (left, top, height) = place_menu(Area::of(button), (size.width, size.height), window, GAP);
    let style = panel.style();
    let _ = style.set_property("left", &format!("{left}px"));
    let _ = style.set_property("top", &format!("{top}px"));
    // The style sheet caps the height, too; the window can be lower than that.
    let _ = style.set_property("--room", &format!("{height}px"));
}

fn entries(panel: &HtmlElement) -> Vec<HtmlElement> {
    let Ok(found) = panel.query_selector_all(ENTRIES) else {
        return Vec::new();
    };
    (0..found.length())
        .filter_map(|index| found.item(index)?.dyn_into().ok())
        .collect()
}

/// Focuses the entry of the current value, or else the first one.
fn focus_first(panel: &HtmlElement) {
    let entries = entries(panel);
    let current = entries
        .iter()
        .find(|entry| entry.get_attribute("aria-checked").as_deref() == Some("true"));
    if let Some(entry) = current.or(entries.first()) {
        let _ = entry.focus();
    }
}

/// Handles a key inside the menu. None reaches the page behind it.
fn handle_key(event: &KeyboardEvent, panel: &HtmlElement, menu: OpenMenu) {
    event.stop_propagation();
    let key = event.key();
    if matches!(key.as_str(), "Escape" | "Tab") {
        event.prevent_default();
        menu.close();
        return;
    }
    let entries = entries(panel);
    let focused = document().active_element();
    let current = entries
        .iter()
        .position(|entry| Some(entry.unchecked_ref::<web_sys::Element>()) == focused.as_ref());
    let labels = || {
        entries
            .iter()
            .map(|entry| entry.text_content().unwrap_or_default())
            .collect::<Vec<_>>()
    };
    let target = match key.as_str() {
        "ArrowDown" | "ArrowUp" | "Home" | "End" => step(&key, current, entries.len()),
        _ if !event.meta_key() && !event.ctrl_key() => starting_with(&key, current, &labels()),
        _ => None,
    };
    if let Some(entry) = target.and_then(|index| entries.get(index)) {
        event.prevent_default();
        let _ = entry.focus();
    }
}

/// Where a navigation key leads from the entry at `current` among `count`, around the ends.
fn step(key: &str, current: Option<usize>, count: usize) -> Option<usize> {
    let last = count.checked_sub(1)?;
    Some(match (key, current) {
        ("ArrowDown", Some(index)) if index < last => index + 1,
        ("ArrowUp", Some(index)) if index > 0 => index - 1,
        ("End" | "ArrowUp", _) => last,
        _ => 0,
    })
}

/// The next entry after `current` whose label starts with the typed `key`.
fn starting_with(key: &str, current: Option<usize>, labels: &[String]) -> Option<usize> {
    let mut typed = key.chars();
    let (letter, None) = (typed.next()?, typed.next()) else {
        return None;
    };
    // Space presses the entry.
    if letter == ' ' {
        return None;
    }
    let letter = letter.to_lowercase().to_string();
    let after = current.map_or(0, |index| index + 1);
    (after..labels.len())
        .chain(0..after.min(labels.len()))
        .find(|&index| labels[index].trim().to_lowercase().starts_with(&letter))
}

/// An entry. `checked` makes it one of several values and marks the current one; `color` adds
/// the dot of a colour-coded value.
#[component]
pub fn MenuItem(
    #[prop(into, optional)] checked: Option<Signal<bool>>,
    #[prop(optional_no_strip)] color: Option<String>,
    on_select: impl Fn() + 'static,
    children: Children,
) -> impl IntoView {
    let menu = expect_context::<OpenMenu>();
    let role = if checked.is_some() {
        "menuitemradio"
    } else {
        "menuitem"
    };
    let is_checked = move || checked.is_some_and(|checked| checked.get());
    view! {
        <button
            type="button"
            class="menu-item"
            role=role
            tabindex="-1"
            aria-checked=move || checked.map(|checked| checked.get().to_string())
            on:click=move |_| {
                // First, so that a dialog the entry opens gives the focus back to the button.
                menu.close();
                on_select();
            }
        >
            {color.map(|color| view! { <Dot color /> })}
            <span class="ellipsis">{children()}</span>
            <Show when=is_checked>
                <Icon icon=icondata::LuCheck />
            </Show>
        </button>
    }
}

/// The line between groups of entries.
#[component]
pub fn MenuDivider() -> impl IntoView {
    view! { <div class="menu-divider" role="separator" /> }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn navigation_keys_wrap_around_the_ends() {
        assert_eq!(step("ArrowDown", Some(0), 3), Some(1));
        assert_eq!(step("ArrowDown", Some(2), 3), Some(0));
        assert_eq!(step("ArrowDown", None, 3), Some(0));
        assert_eq!(step("ArrowUp", Some(0), 3), Some(2));
        assert_eq!(step("ArrowUp", None, 3), Some(2));
        assert_eq!(step("Home", Some(2), 3), Some(0));
        assert_eq!(step("End", Some(0), 3), Some(2));
        assert_eq!(step("End", None, 0), None);
    }

    #[test]
    fn a_letter_leads_to_the_next_entry_that_starts_with_it() {
        let labels = ["Auto", "Miete", "Ärzte", "Mobilität"].map(str::to_owned);
        assert_eq!(starting_with("m", None, &labels), Some(1));
        assert_eq!(starting_with("M", Some(1), &labels), Some(3));
        assert_eq!(starting_with("m", Some(3), &labels), Some(1));
        assert_eq!(starting_with("ä", None, &labels), Some(2));
        assert_eq!(starting_with("x", None, &labels), None);
        assert_eq!(starting_with(" ", None, &labels), None);
        assert_eq!(starting_with("Shift", None, &labels), None);
    }
}
