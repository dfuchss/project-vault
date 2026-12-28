//! A list of thousands of rows of which only the visible ones are in the page.

use super::unique_id;
use leptos::html;
use leptos::prelude::*;
use leptos::text_prop::TextProp;
use std::hash::Hash;
use std::ops::Range;
use wasm_bindgen::prelude::*;
use web_sys::ResizeObserver;

/// Rows rendered beyond each edge, so that scrolling shows no gaps.
const OVERSCAN: usize = 8;

/// Makes a list a grid that is worked with the keyboard: the focus stays on the list, and the
/// arrow keys, Home, End and the page keys move its active row. Every row must render its
/// content into elements with `role="gridcell"`.
#[derive(Clone, Copy)]
pub struct Cursor {
    /// The index of the active row.
    pub active: Signal<Option<usize>>,
    /// Asks to make another row the active one.
    pub on_move: Callback<CursorMove>,
    /// Whether the row with this index is picked, such as for a bulk action.
    pub is_picked: Callback<usize, bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CursorMove {
    pub from: Option<usize>,
    pub to: usize,
    /// With shift: pick the rows on the way.
    pub extend: bool,
}

/// A scrolling list that fills its container. Every row is `row_height` CSS pixels high, whatever
/// `row` renders. A row is rendered again when its `key` changes, so the key must cover whatever
/// the row shows, not just the id.
#[component]
pub fn VirtualList<T, K, V>(
    #[prop(into)] label: TextProp,
    #[prop(into)] items: Signal<Vec<T>>,
    row_height: u32,
    key: impl Fn(&T) -> K + Clone + Send + Sync + 'static,
    row: impl Fn(T) -> V + Clone + Send + Sync + 'static,
    #[prop(optional)] cursor: Option<Cursor>,
) -> impl IntoView
where
    T: Clone + Send + Sync + 'static,
    K: Eq + Hash + 'static,
    V: IntoView + 'static,
{
    let list = NodeRef::<html::Div>::new();
    let scrolled = RwSignal::new(0);
    let height = RwSignal::new(0);
    observe_height(list, height);
    let count = Memo::new(move |_| items.with(Vec::len));
    let visible =
        Memo::new(move |_| visible_rows(scrolled.get(), height.get(), row_height, count.get()));
    let list_id = StoredValue::new(unique_id("list"));
    let place = RowPlace {
        list_id,
        row_height,
        count,
        cursor,
    };
    let rows = move || {
        let range = visible.get();
        items.with(|items| with_indices(items, range))
    };
    view! {
        <div
            class="virtual-list"
            role=if cursor.is_some() { "grid" } else { "list" }
            tabindex="0"
            aria-label=move || label.get().to_string()
            aria-multiselectable=cursor.map(|_| "true")
            aria-rowcount=move || cursor.map(|_| count.get())
            aria-activedescendant=move || visible.with(|visible| place.active_id(visible))
            node_ref=list
            on:keydown=move |event| {
                if let Some(list) = list.get_untracked() {
                    place.move_cursor(&event, &list);
                }
            }
            on:scroll=move |_| {
                if let Some(list) = list.get_untracked() {
                    scrolled.set(list.scroll_top());
                }
            }
        >
            <div
                class="virtual-rows"
                role=cursor.map(|_| "rowgroup")
                style:height=move || pixels(count.get(), row_height)
            >
                <For
                    each=rows
                    key=move |(index, item)| (*index, key(item))
                    children=move |(index, item)| {
                        let content = row(item);
                        view! {
                            <RowFrame index place>
                                {content}
                            </RowFrame>
                        }
                    }
                />
            </div>
        </div>
    }
}

fn with_indices<T: Clone>(items: &[T], range: Range<usize>) -> Vec<(usize, T)> {
    range.map(|index| (index, items[index].clone())).collect()
}

/// What a row must know of its list.
#[derive(Clone, Copy)]
struct RowPlace {
    list_id: StoredValue<String>,
    row_height: u32,
    count: Memo<usize>,
    cursor: Option<Cursor>,
}

impl RowPlace {
    fn row_id(self, index: usize) -> String {
        self.list_id.with_value(|list| format!("{list}-{index}"))
    }

    /// The id of the active row while it is one of the `rendered` ones: only those can be
    /// referred to.
    fn active_id(self, rendered: &Range<usize>) -> Option<String> {
        let active = self.cursor?.active.get()?;
        rendered.contains(&active).then(|| self.row_id(active))
    }

    /// Moves the cursor if that is what the key does.
    fn move_cursor(self, event: &web_sys::KeyboardEvent, list: &web_sys::HtmlDivElement) {
        let Some(cursor) = self.cursor else {
            return;
        };
        let from = cursor.active.get_untracked();
        let height = list.client_height();
        let page = (height.max(0).unsigned_abs() / self.row_height).max(1) as usize;
        let count = self.count.get_untracked();
        if let Some(to) = cursor_target(&event.key(), from, page, count) {
            event.prevent_default();
            list.set_scroll_top(revealing(to, list.scroll_top(), height, self.row_height));
            let extend = event.shift_key();
            cursor.on_move.run(CursorMove { from, to, extend });
        }
    }
}

#[component]
fn RowFrame(index: usize, place: RowPlace, children: Children) -> impl IntoView {
    let RowPlace {
        row_height,
        count,
        cursor,
        ..
    } = place;
    let is_active =
        move || cursor.is_some_and(|cursor| cursor.active.with(|active| *active == Some(index)));
    let is_picked = move || cursor.map(|cursor| cursor.is_picked.run(index).to_string());
    view! {
        <div
            class="virtual-row"
            class:active=is_active
            id=place.row_id(index)
            role=if cursor.is_some() { "row" } else { "listitem" }
            aria-posinset=cursor.is_none().then_some(index + 1)
            aria-setsize=move || cursor.is_none().then(|| count.get())
            aria-rowindex=cursor.map(|_| index + 1)
            aria-selected=is_picked
            style:top=pixels(index, row_height)
            style:height=pixels(1, row_height)
        >
            {children()}
        </div>
    }
}

/// Where a key leads from the active row among `count`; None if it does not move there.
fn cursor_target(key: &str, active: Option<usize>, page: usize, count: usize) -> Option<usize> {
    let last = count.checked_sub(1)?;
    Some(match (key, active) {
        ("ArrowDown" | "ArrowUp" | "PageDown" | "PageUp" | "Home", None) | ("Home", _) => 0,
        ("ArrowDown", Some(index)) => (index + 1).min(last),
        ("ArrowUp", Some(index)) => index.saturating_sub(1).min(last),
        ("PageDown", Some(index)) => (index + page).min(last),
        ("PageUp", Some(index)) => index.saturating_sub(page).min(last),
        ("End", _) => last,
        _ => return None,
    })
}

/// The scroll position nearest to `scrolled` that shows the whole row in a list `height` high.
fn revealing(row: usize, scrolled: i32, height: i32, row_height: u32) -> i32 {
    let edge = |rows: usize| i32::try_from(rows * row_height as usize).unwrap_or(i32::MAX);
    scrolled.max(edge(row + 1) - height).min(edge(row))
}

fn pixels(rows: usize, row_height: u32) -> String {
    format!("{}px", rows * row_height as usize)
}

/// The rows to render in a list `height` pixels high that is scrolled down by `scrolled`.
fn visible_rows(scrolled: i32, height: i32, row_height: u32, count: usize) -> Range<usize> {
    let row_at = |pixels: i32| pixels.max(0).unsigned_abs().div_euclid(row_height) as usize;
    let end = (row_at(scrolled.saturating_add(height)) + 1 + OVERSCAN).min(count);
    // Shrinking the list leaves the scroll position beyond its end for a moment.
    let start = row_at(scrolled).saturating_sub(OVERSCAN).min(end);
    start..end
}

/// Keeps `height` at the height of `list`, also when the layout around it changes.
fn observe_height(list: NodeRef<html::Div>, height: RwSignal<i32>) {
    let observed = StoredValue::new_local(None);
    Effect::new(move |_| {
        let Some(element) = list.get() else {
            return;
        };
        let measured = element.clone();
        let resized = Closure::<dyn FnMut()>::new(move || height.set(measured.client_height()));
        if let Ok(observer) = ResizeObserver::new(resized.as_ref().unchecked_ref()) {
            // Reports the first height, too.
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_rows_in_view_and_the_overscan_are_rendered() {
        assert_eq!(visible_rows(0, 400, 40, 10_000), 0..19);
        assert_eq!(visible_rows(40_000, 400, 40, 10_000), 992..1019);
        assert_eq!(visible_rows(399_600, 400, 40, 10_000), 9982..10_000);
        assert_eq!(visible_rows(0, 400, 40, 3), 0..3);
        assert_eq!(visible_rows(0, 400, 40, 0), 0..0);
        assert_eq!(visible_rows(40_000, 400, 40, 5), 5..5);
    }

    #[test]
    fn keys_move_the_cursor_and_stop_at_the_ends() {
        let target = |key, active| cursor_target(key, active, 10, 25);
        assert_eq!(target("ArrowDown", None), Some(0));
        assert_eq!(target("ArrowDown", Some(24)), Some(24));
        assert_eq!(target("ArrowUp", Some(0)), Some(0));
        assert_eq!(target("PageDown", Some(20)), Some(24));
        assert_eq!(target("PageUp", Some(12)), Some(2));
        assert_eq!(target("End", None), Some(24));
        assert_eq!(target("Enter", Some(3)), None);
        assert_eq!(cursor_target("End", None, 10, 0), None);
    }

    #[test]
    fn the_list_scrolls_only_as_far_as_the_cursor_needs() {
        assert_eq!(revealing(3, 0, 400, 40), 0);
        assert_eq!(revealing(10, 0, 400, 40), 40);
        assert_eq!(revealing(2, 200, 400, 40), 80);
    }
}
