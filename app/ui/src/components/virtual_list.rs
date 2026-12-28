//! A list of thousands of rows of which only the visible ones are in the page.

use leptos::html;
use leptos::prelude::*;
use leptos::text_prop::TextProp;
use std::hash::Hash;
use std::ops::Range;
use wasm_bindgen::prelude::*;
use web_sys::ResizeObserver;

/// Rows rendered beyond each edge, so that scrolling shows no gaps.
const OVERSCAN: usize = 8;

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
    let rows = move || {
        let range = visible.get();
        items.with(|items| {
            range
                .map(|index| (index, items[index].clone()))
                .collect::<Vec<_>>()
        })
    };
    view! {
        <div
            class="virtual-list"
            role="list"
            tabindex="0"
            aria-label=move || label.get().to_string()
            node_ref=list
            on:scroll=move |_| {
                if let Some(list) = list.get_untracked() {
                    scrolled.set(list.scroll_top());
                }
            }
        >
            <div class="virtual-rows" style:height=move || pixels(count.get(), row_height)>
                <For
                    each=rows
                    key=move |(index, item)| (*index, key(item))
                    children=move |(index, item)| {
                        view! {
                            <div
                                class="virtual-row"
                                role="listitem"
                                aria-posinset=index + 1
                                aria-setsize=move || count.get()
                                style:top=pixels(index, row_height)
                                style:height=pixels(1, row_height)
                            >
                                {row(item)}
                            </div>
                        }
                    }
                />
            </div>
        </div>
    }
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
}
