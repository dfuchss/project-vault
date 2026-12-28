//! The building blocks of every screen. Texts come in as [`TextProp`](leptos::text_prop::TextProp):
//! a string, or a closure that follows the language (`localized(common::save)`).

pub mod button;
pub mod callout;
pub mod card;
pub mod charts;
pub mod chip;
pub mod color_picker;
pub mod confirm;
pub mod dialog;
pub mod empty_state;
pub mod fields;
pub mod icon;
pub mod menu;
mod placement;
pub mod search_field;
pub mod search_select;
pub mod segmented;
pub mod select;
pub mod submission;
pub mod switch;
pub mod toast;
pub mod tooltip;
pub mod virtual_list;

use std::sync::atomic::{AtomicUsize, Ordering};

/// An id no other element of the page has, to refer to an element from an ARIA attribute.
fn unique_id(prefix: &str) -> String {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    format!("{prefix}-{}", NEXT.fetch_add(1, Ordering::Relaxed))
}
