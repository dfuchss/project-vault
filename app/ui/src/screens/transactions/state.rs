//! What the parts of a transaction pane share: the rows, what of them is shown, the open row and
//! the picked ones.

use super::filters::Filters;
use crate::components::virtual_list::CursorMove;
use leptos::html;
use leptos::prelude::*;
use vault_protocol::{Selection, TransactionRow};
use wasm_bindgen::JsCast;

/// A row of the list by its place in [`ListState::rows`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ListedRow {
    pub index: usize,
    /// Counts the changes of the rows, so that the list looks at them again after each.
    revision: u32,
}

#[derive(Clone, Copy)]
pub(super) struct ListState {
    pub rows: Memo<Vec<TransactionRow>>,
    pub filters: Filters,
    /// What passes the filters, in the order shown.
    pub visible: Memo<Vec<ListedRow>>,
    /// The id of the row in the inspector.
    pub opened: RwSignal<Option<String>>,
    pub opened_row: Memo<Option<TransactionRow>>,
    /// Where the open row is in the list.
    pub active: Memo<Option<usize>>,
    selection: RwSignal<Selection>,
    /// The picked rows that still exist, also those the filters hide.
    pub picked: Memo<Vec<TransactionRow>>,
    /// Whether the category picker of the inspector is open.
    pub picker_open: RwSignal<bool>,
    /// Whether the category picker for the picked rows is open.
    pub bulk_picker_open: RwSignal<bool>,
    /// Whether the category manager is open.
    pub manager_open: RwSignal<bool>,
    /// The element around the list.
    pub list: NodeRef<html::Div>,
    /// The row whose category was just set, and where it was.
    filed: StoredValue<Option<(String, usize)>>,
}

impl ListState {
    pub(super) fn new(rows: Signal<Vec<TransactionRow>>) -> Self {
        // Kept, as the signal may put them together anew on every read.
        let rows = Memo::new(move |_| rows.get());
        let revision = Memo::new(move |previous: Option<&u32>| {
            rows.track();
            previous.map_or(0, |revision| revision.wrapping_add(1))
        });
        let filters = Filters::new(rows);
        let visible = Memo::new(move |_| {
            let revision = revision.get();
            let shown = rows.with(|rows| filters.applied.with(|filter| filter.apply(rows)));
            let listed = |index| ListedRow { index, revision };
            shown.into_iter().map(listed).collect::<Vec<_>>()
        });
        let opened = RwSignal::new(None::<String>);
        let selection = RwSignal::new(Selection::default());
        let state = Self {
            rows,
            filters,
            visible,
            opened,
            opened_row: Memo::new(move |_| {
                let id = opened.get()?;
                rows.with(|rows| rows.iter().find(|row| row.id == id).cloned())
            }),
            active: Memo::new(move |_| {
                let id = opened.get()?;
                rows.with(|rows| {
                    visible.with(|visible| visible.iter().position(|row| rows[row.index].id == id))
                })
            }),
            selection,
            picked: Memo::new(move |_| {
                let is_picked =
                    |row: &&TransactionRow| selection.with(|selection| selection.contains(&row.id));
                rows.with(|rows| rows.iter().filter(is_picked).cloned().collect())
            }),
            picker_open: RwSignal::new(false),
            bulk_picker_open: RwSignal::new(false),
            manager_open: RwSignal::new(false),
            list: NodeRef::new(),
            filed: StoredValue::new(None),
        };
        Effect::new(move |_| {
            state.visible.track();
            state.go_on_after_filing();
        });
        state
    }

    /// Calls `use_ids` with the ids of the shown rows, in their order.
    pub(super) fn with_visible_ids<T>(self, use_ids: impl FnOnce(&[&str]) -> T) -> T {
        self.rows.with_untracked(|rows| {
            self.visible.with_untracked(|visible| {
                let ids: Vec<&str> = visible
                    .iter()
                    .map(|row| rows[row.index].id.as_str())
                    .collect();
                use_ids(&ids)
            })
        })
    }

    pub(super) fn is_picked(self, place: usize) -> bool {
        let Some(listed) = self.visible.with(|visible| visible.get(place).copied()) else {
            return false;
        };
        self.rows.with(|rows| {
            let picked = |row: &TransactionRow| self.selection.with(|all| all.contains(&row.id));
            rows.get(listed.index).is_some_and(picked)
        })
    }

    /// How many of the shown rows are picked.
    pub(super) fn picked_visible(self) -> usize {
        self.rows.with(|rows| {
            self.selection.with(|selection| {
                let is_picked = |row: &&ListedRow| selection.contains(&rows[row.index].id);
                self.visible
                    .with(|visible| visible.iter().filter(is_picked).count())
            })
        })
    }

    /// A click on the checkbox of a row, with shift for the range since the last one.
    pub(super) fn toggle(self, id: &str, extend: bool) {
        self.with_visible_ids(|ids| {
            self.selection
                .update(|selection| selection.click(ids, id, extend));
        });
    }

    pub(super) fn pick_all_visible(self) {
        self.with_visible_ids(|ids| self.selection.update(|selection| selection.add(ids)));
    }

    pub(super) fn clear_picks(self) {
        self.selection.update(Selection::clear);
    }

    /// Opens the row the cursor moved to. With shift, picks the rows on the way.
    pub(super) fn move_to(self, step: CursorMove) {
        let id_at =
            |place: usize| self.with_visible_ids(|ids| ids.get(place).map(|&id| id.to_owned()));
        let Some(target) = id_at(step.to) else {
            return;
        };
        if step.extend {
            if let Some(start) = step.from.and_then(id_at)
                && !self.selection.with_untracked(|all| all.contains(&start))
            {
                self.toggle(&start, false);
            }
            self.toggle(&target, true);
        }
        self.opened.set(Some(target));
    }

    pub(super) fn close_inspector(self) {
        self.opened.set(None);
        self.focus_list();
    }

    /// Whether the keyboard works the list.
    pub(super) fn has_focus(self) -> bool {
        let focused = document().active_element();
        self.list
            .get_untracked()
            .is_some_and(|list| list.contains(focused.as_ref().map(AsRef::as_ref)))
    }

    /// Puts the keyboard back to the list, such as after a choice in the inspector.
    pub(super) fn focus_list(self) {
        let grid = self
            .list
            .get_untracked()
            .and_then(|list| list.query_selector("[role=grid]").ok().flatten())
            .and_then(|grid| grid.dyn_into::<web_sys::HtmlElement>().ok());
        if let Some(grid) = grid {
            let _ = grid.focus();
        }
    }

    /// To be called before the rows are fetched again because the category of a row changed.
    pub(super) fn remember_filed(self, id: &str) {
        let is_open = self
            .opened
            .with_untracked(|opened| opened.as_deref() == Some(id));
        let place = self.active.get_untracked().filter(|_| is_open);
        self.filed
            .set_value(place.map(|place| (id.to_owned(), place)));
    }

    /// If the filed row has left the list, opens the one that took its place, so that a list is
    /// filed without looking for the next row each time.
    fn go_on_after_filing(self) {
        let Some((id, place)) = self.filed.try_update_value(Option::take).flatten() else {
            return;
        };
        let is_open = self
            .opened
            .with_untracked(|opened| opened.as_ref() == Some(&id));
        if !is_open || self.active.get_untracked().is_some() {
            return;
        }
        // Meant for the row that is gone.
        self.picker_open.set(false);
        let next = self.with_visible_ids(|ids| {
            let last = ids.len().checked_sub(1)?;
            Some(ids[place.min(last)].to_owned())
        });
        self.opened.set(next);
    }
}
