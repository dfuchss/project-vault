//! What makes the months of a chart reachable: an invisible target over each slot for the
//! pointer and the keyboard, and the tooltip of the one in use. The targets are HTML over the
//! drawing, so that focus and hover work like everywhere else.

use super::geometry::Slots;
use leptos::html;
use leptos::prelude::*;
use leptos::text_prop::TextProp;
use wasm_bindgen::JsCast;
use web_sys::HtmlElement;

/// One line of a tooltip: a value and what it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Reading {
    pub name: &'static str,
    pub value: String,
    /// The class of the coloured key, if a mark of the chart shows the value.
    pub key: Option<&'static str>,
}

/// A data point as text: for the tooltip and, on one line, for screen readers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct PointText {
    pub title: String,
    pub readings: Vec<Reading>,
}

impl PointText {
    fn spoken(&self) -> String {
        let readings: Vec<String> = self
            .readings
            .iter()
            .map(|reading| format!("{} {}", reading.name, reading.value))
            .collect();
        format!("{}: {}", self.title, readings.join(", "))
    }
}

/// Which points are in use, shared by the targets of a chart.
#[derive(Clone, Copy)]
struct Use {
    /// The point under the pointer or with the focus.
    active: RwSignal<Option<usize>>,
    /// The point that had the focus last.
    focused: RwSignal<Option<usize>>,
    selected: Signal<Option<usize>>,
    on_select: Option<Callback<usize>>,
    last: usize,
}

impl Use {
    /// The one point Tab reaches.
    fn tab_stop(self) -> usize {
        self.focused
            .get()
            .or(self.selected.get())
            .unwrap_or(self.last)
    }

    fn select(self, index: usize) {
        if let Some(on_select) = self.on_select {
            on_select.run(index);
        }
    }

    fn leave(self, index: usize) {
        if self.active.get_untracked() == Some(index) {
            self.active.set(None);
        }
    }
}

/// The targets over the `slots`, one per text. Tab reaches one of them, the arrow keys, Home
/// and End the others. With `on_select`, they are buttons and `selected` is the pressed one.
#[component]
pub(super) fn PointTargets(
    #[prop(into)] label: TextProp,
    texts: Vec<PointText>,
    slots: Slots,
    /// The point under the pointer or with the focus.
    active: RwSignal<Option<usize>>,
    #[prop(into, optional)] selected: Signal<Option<usize>>,
    #[prop(optional)] on_select: Option<Callback<usize>>,
) -> impl IntoView {
    let group = NodeRef::<html::Div>::new();
    let points = Use {
        active,
        focused: RwSignal::new(None),
        selected,
        on_select,
        last: texts.len().saturating_sub(1),
    };
    let handle_key = move |event: web_sys::KeyboardEvent| {
        let current = untrack(|| points.tab_stop());
        if matches!(event.key().as_str(), "Enter" | " ") {
            event.prevent_default();
            points.select(current);
        } else if let Some(target) = next_point(&event.key(), current, points.last) {
            event.prevent_default();
            if let Some(group) = group.get_untracked() {
                focus_point(&group, target);
            }
        }
    };
    let targets = texts
        .iter()
        .enumerate()
        .map(|(index, text)| view! { <PointTarget index name=text.spoken() slots points /> })
        .collect_view();
    view! {
        <div
            class="chart-targets"
            role="group"
            aria-label=move || label.get().to_string()
            node_ref=group
            on:keydown=handle_key
        >
            {targets}
        </div>
    }
}

#[component]
fn PointTarget(index: usize, name: String, slots: Slots, points: Use) -> impl IntoView {
    let is_button = points.on_select.is_some();
    let pressed = move || is_button.then(|| (points.selected.get() == Some(index)).to_string());
    view! {
        <div
            class="chart-target"
            // Without an action it is a value to read, not a button.
            role=if is_button { "button" } else { "img" }
            aria-label=name
            aria-pressed=pressed
            tabindex=move || if points.tab_stop() == index { "0" } else { "-1" }
            style:left=format!("{:.2}px", slots.start(index))
            style:width=format!("{:.2}px", slots.width())
            on:pointerenter=move |_| points.active.set(Some(index))
            on:pointerleave=move |_| points.leave(index)
            on:focus=move |_| {
                points.focused.set(Some(index));
                points.active.set(Some(index));
            }
            on:blur=move |_| points.leave(index)
            on:click=move |_| points.select(index)
        />
    }
}

fn focus_point(group: &HtmlElement, index: usize) {
    let target = group
        .query_selector_all(".chart-target")
        .ok()
        .and_then(|targets| targets.item(u32::try_from(index).ok()?))
        .and_then(|target| target.dyn_into::<HtmlElement>().ok());
    if let Some(target) = target {
        let _ = target.focus();
    }
}

/// The point a key leads to from `current`; it stops at the ends, as time does.
fn next_point(key: &str, current: usize, last: usize) -> Option<usize> {
    match key {
        "ArrowLeft" => Some(current.saturating_sub(1)),
        "ArrowRight" => Some((current + 1).min(last)),
        "Home" => Some(0),
        "End" => Some(last),
        _ => None,
    }
}

/// The values of the active point, beside its guide line and on the side with more room.
#[component]
pub(super) fn PointTooltip(
    texts: Vec<PointText>,
    slots: Slots,
    width: f64,
    active: RwSignal<Option<usize>>,
) -> impl IntoView {
    move || {
        let index = active.get()?;
        let text = texts.get(index)?;
        let (side, distance) = tooltip_place(slots.center(index), width);
        let distance = format!("{distance:.2}px");
        let (left, right) = match side {
            Side::Right => (Some(distance), None),
            Side::Left => (None, Some(distance)),
        };
        let readings = text
            .readings
            .iter()
            .map(|reading| {
                view! {
                    <span class=format!(
                        "chart-key {}",
                        reading.key.unwrap_or_default(),
                    )></span>
                    <span>{reading.name}</span>
                    <strong class="tabular">{reading.value.clone()}</strong>
                }
            })
            .collect_view();
        Some(view! {
            // The target's name says the same.
            <div class="chart-tooltip" aria-hidden="true" style:left=left style:right=right>
                <strong>{text.title.clone()}</strong>
                <div class="chart-readings">{readings}</div>
            </div>
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Left,
    Right,
}

/// On which side of the guide line at `x` the tooltip goes, and how far it is from the edge of
/// the drawing it is measured from: the left one for the right side, and the other way round.
fn tooltip_place(x: f64, width: f64) -> (Side, f64) {
    const GAP: f64 = 12.0;
    if x < width / 2.0 {
        (Side::Right, x + GAP)
    } else {
        (Side::Left, width - x + GAP)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_move_between_the_points_and_stop_at_the_ends() {
        assert_eq!(next_point("ArrowLeft", 3, 11), Some(2));
        assert_eq!(next_point("ArrowLeft", 0, 11), Some(0));
        assert_eq!(next_point("ArrowRight", 11, 11), Some(11));
        assert_eq!(next_point("Home", 5, 11), Some(0));
        assert_eq!(next_point("End", 5, 11), Some(11));
        assert_eq!(next_point("Tab", 5, 11), None);
    }

    #[test]
    fn the_tooltip_goes_to_the_side_with_more_room() {
        assert_eq!(tooltip_place(100.0, 600.0), (Side::Right, 112.0));
        assert_eq!(tooltip_place(500.0, 600.0), (Side::Left, 112.0));
    }

    #[test]
    fn a_point_is_read_as_one_sentence() {
        let reading = |name, value: &str| Reading {
            name,
            value: value.to_owned(),
            key: None,
        };
        let text = PointText {
            title: "July 2026".to_owned(),
            readings: vec![reading("Income", "1 €"), reading("Net", "-2 €")],
        };
        assert_eq!(text.spoken(), "July 2026: Income 1 €, Net -2 €");
    }
}
