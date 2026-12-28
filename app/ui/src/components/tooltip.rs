//! The hints of controls with `data-tooltip`: one floating element, placed by the control under
//! the pointer (or with the keyboard focus) and kept inside the window. It describes its control
//! (`aria-describedby`) unless it only repeats the control's name. A click, a key press, a scroll
//! or a resize hides it.

use super::placement::{Area, beside, keep_inside, window_size};
use leptos::ev;
use leptos::prelude::{document, window_event_listener};
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::JsCast;
use web_sys::{Element, EventTarget, HtmlElement};

const GAP: f64 = 6.0;
/// The id of the hint, for the `aria-describedby` of its control.
const ID: &str = "tooltip";

/// The floating hint and the control it belongs to.
#[derive(Clone)]
struct Hint {
    element: HtmlElement,
    control: Rc<RefCell<Option<Element>>>,
}

impl Hint {
    fn new() -> Option<Self> {
        let element: HtmlElement = document().create_element("div").ok()?.dyn_into().ok()?;
        element.set_class_name("tooltip");
        element.set_id(ID);
        // Out of the accessibility tree; a description may still refer to it.
        let _ = element.set_attribute("aria-hidden", "true");
        Some(Self {
            element,
            control: Rc::default(),
        })
    }

    /// Shows the hint of `control`; inside an open dialog, which covers the rest of the page.
    fn show(&self, control: Element) {
        self.hide();
        let text = control.get_attribute("data-tooltip").unwrap_or_default();
        let dialog = control.closest("dialog[open]").ok().flatten();
        let container = dialog.or_else(|| document().body().map(JsCast::unchecked_into));
        let (Some(container), false) = (container, text.trim().is_empty()) else {
            return;
        };
        if self.element.parent_element().as_ref() != Some(&container) {
            let _ = container.append_child(&self.element);
        }
        self.element.set_text_content(Some(&text));
        self.place(&control);
        let _ = self.element.class_list().add_1("visible");
        if control.get_attribute("aria-label").as_ref() != Some(&text)
            && !control.has_attribute("aria-describedby")
        {
            let _ = control.set_attribute("aria-describedby", ID);
        }
        self.control.replace(Some(control));
    }

    fn place(&self, control: &Element) {
        let style = self.element.style();
        // Measured at the window's left edge, where nothing narrows it.
        let _ = style.set_property("left", "0px");
        let size = Area::of(&self.element);
        let anchor = Area::of(control);
        let Some((width, height)) = window_size() else {
            return;
        };
        let centred = anchor.left + (anchor.width - size.width) / 2.0;
        let left = keep_inside(centred, size.width, width);
        let top = beside(anchor, size.height, GAP, height);
        let _ = style.set_property("left", &format!("{left}px"));
        let _ = style.set_property("top", &format!("{top}px"));
    }

    fn hide(&self) {
        let _ = self.element.class_list().remove_1("visible");
        if let Some(control) = self.control.take()
            && control.get_attribute("aria-describedby").as_deref() == Some(ID)
        {
            let _ = control.remove_attribute("aria-describedby");
        }
    }

    /// The pointer or the focus reached `target`: shows the hint of its control, if it has one.
    fn follow(&self, target: Option<EventTarget>) {
        let control = target
            .and_then(|target| target.dyn_into::<Element>().ok())
            .and_then(|element| element.closest("[data-tooltip]").ok().flatten());
        if *self.control.borrow() == control {
            return;
        }
        match control {
            Some(control) => self.show(control),
            None => self.hide(),
        }
    }
}

/// Shows the hints of the page's controls from now on.
pub fn install() {
    let Some(hint) = Hint::new() else {
        return;
    };
    let over = hint.clone();
    let _ = window_event_listener(ev::mouseover, move |event| over.follow(event.target()));
    let out = hint.clone();
    let _ = window_event_listener(ev::mouseout, move |event| {
        // Out of the window.
        if event.related_target().is_none() {
            out.hide();
        }
    });
    let focus = hint.clone();
    let _ = window_event_listener(ev::focusin, move |event| {
        let target = event.target();
        let by_keyboard = target
            .as_ref()
            .and_then(|target| target.dyn_ref::<Element>())
            .is_some_and(|element| element.matches(":focus-visible").unwrap_or(false));
        if by_keyboard {
            focus.follow(target);
        }
    });
    let blur = hint.clone();
    let _ = window_event_listener(ev::focusout, move |_| blur.hide());
    let press = hint.clone();
    let _ = window_event_listener(ev::mousedown, move |_| press.hide());
    let key = hint.clone();
    let _ = window_event_listener(ev::keydown, move |_| key.hide());
    let wheel = hint.clone();
    let _ = window_event_listener(ev::wheel, move |_| wheel.hide());
    let _ = window_event_listener(ev::resize, move |_| hint.hide());
}
