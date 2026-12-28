//! The width a chart has.

use leptos::html;
use leptos::prelude::*;
use wasm_bindgen::prelude::*;
use web_sys::ResizeObserver;

/// The width of `container` in CSS pixels, which follows the layout; zero until it is known.
pub(super) fn observe_width(container: NodeRef<html::Div>) -> Signal<f64> {
    let width = RwSignal::new(0);
    let observed = StoredValue::new_local(None);
    Effect::new(move |_| {
        let Some(element) = container.get() else {
            return;
        };
        let measured = element.clone();
        let resized = Closure::<dyn FnMut()>::new(move || {
            // Whole pixels, and only if they changed: a chart is drawn anew for each.
            let current = measured.client_width();
            if width
                .try_get_untracked()
                .is_some_and(|last| last != current)
            {
                width.set(current);
            }
        });
        if let Ok(observer) = ResizeObserver::new(resized.as_ref().unchecked_ref()) {
            // Reports the first width, too.
            observer.observe(&element);
            observed.set_value(Some((observer, resized)));
        }
    });
    on_cleanup(move || {
        observed.update_value(|observed| {
            if let Some((observer, _)) = observed.take() {
                observer.disconnect();
            }
        });
    });
    Signal::derive(move || f64::from(width.get()))
}
