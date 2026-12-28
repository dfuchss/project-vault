//! Every component on one page, in debug builds at `/#gallery`: to look at them in both themes,
//! and for the browser tests of what no screen uses yet.

use crate::components::button::{Button, ButtonKind, IconButton};
use crate::components::callout::Callout;
use crate::components::card::Card;
use crate::components::chip::{Badge, BadgeKind, Chip};
use crate::components::dialog::{DialogActions, Modal};
use crate::components::empty_state::EmptyState;
use crate::components::fields::{AmountInput, DateInput, TextInput};
use crate::components::menu::MenuItem;
use crate::components::segmented::Segmented;
use crate::components::select::{Choice, SelectPill};
use crate::components::toast::{ToastStack, Toasts};
use crate::components::virtual_list::VirtualList;
use crate::format;
use leptos::prelude::*;

pub(crate) fn requested() -> bool {
    window()
        .location()
        .hash()
        .is_ok_and(|hash| hash == "#gallery")
}

#[component]
pub(crate) fn Gallery() -> impl IntoView {
    Toasts::provide();
    view! {
        <main class="gallery">
            <h1>"Components"</h1>
            <Buttons />
            <Menus />
            <Fields />
            <Labels />
            <Rows />
        </main>
        <ToastStack />
    }
}

#[component]
fn Buttons() -> impl IntoView {
    let toasts = expect_context::<Toasts>();
    let open = RwSignal::new(false);
    let name = RwSignal::new(String::new());
    view! {
        <Card>
            <div class="row">
                <Button
                    kind=ButtonKind::Primary
                    on_click=move || {
                        toasts
                            .undoable(
                                "3 transactions set to Lebensmittel.",
                                "Undo",
                                move || toasts.info("Undone."),
                            );
                    }
                >
                    "Save"
                </Button>
                <Button on_click=move || open.set(true)>"Open dialog"</Button>
                <Button
                    kind=ButtonKind::Danger
                    on_click=move || toasts.error("The file cannot be read.")
                >
                    "Delete"
                </Button>
                <Button kind=ButtonKind::Quiet on_click=|| ()>
                    "Reset"
                </Button>
                <Button disabled=true on_click=|| ()>
                    "Disabled"
                </Button>
                <IconButton icon=icondata::LuRefreshCw label="Refresh prices" on_click=|| () />
            </div>
        </Card>
        <Modal open on_close=move || open.set(false) title="Rename profile">
            <TextInput label="Name" value=name />
            <CategoryPill />
            <DialogActions>
                <Button on_click=move || open.set(false)>"Cancel"</Button>
                <Button kind=ButtonKind::Primary on_click=move || open.set(false)>
                    "Save"
                </Button>
            </DialogActions>
        </Modal>
    }
}

#[component]
fn Menus() -> impl IntoView {
    let mode = RwSignal::new(0);
    let period = RwSignal::new(Some(1));
    let periods = ["All time", "Last 3 months", "Last 6 months"];
    let choices: Vec<_> = periods
        .into_iter()
        .enumerate()
        .map(|(index, label)| Choice::new(index, label))
        .collect();
    view! {
        <Card>
            <div class="row">
                <SelectPill
                    label="Period"
                    bare=true
                    choices=choices
                    value=period
                    active=Signal::derive(move || period.get() != Some(0))
                    on_select=move |value| period.set(Some(value))
                />
                <CategoryPill />
                <Segmented
                    label="Input"
                    options=vec![(0, "A transaction".into()), (1, "Free text".into())]
                    value=mode
                />
            </div>
        </Card>
    }
}

/// A list too long to show at once.
#[component]
fn CategoryPill() -> impl IntoView {
    const COLORS: [&str; 4] = ["#15616d", "#e4572e", "#4c8bf5", "#2e7d53"];
    let toasts = expect_context::<Toasts>();
    let category = RwSignal::new(None);
    let choices: Vec<_> = (0..30)
        .map(|index| {
            Choice::new(index, format!("Category {index}")).with_color(COLORS[index % COLORS.len()])
        })
        .collect();
    view! {
        <SelectPill
            label="Category"
            placeholder="Any"
            choices=choices
            value=category
            on_select=move |value| category.set(Some(value))
            extra=ChildrenFn::to_children(move || {
                view! {
                    <MenuItem on_select=move || toasts.info("Manage categories")>
                        "Manage categories…"
                    </MenuItem>
                }
            })
        />
    }
}

#[component]
fn Fields() -> impl IntoView {
    let search = RwSignal::new(String::new());
    let date = RwSignal::new(None);
    let amount = RwSignal::new(Some(-123_456));
    let read = move || {
        let date = date.get().map_or_default(format::date);
        let amount = amount.get().map_or_default(format::money);
        format!("{date} | {amount}")
    };
    view! {
        <Card>
            <div class="row">
                <TextInput label="Search" bare=true placeholder="Search purpose" value=search />
                <DateInput label="Date" value=date />
                <AmountInput label="Amount" value=amount />
                <output>{read}</output>
            </div>
        </Card>
    }
}

#[component]
fn Labels() -> impl IntoView {
    let shown = RwSignal::new(true);
    view! {
        <Card>
            <div class="row">
                <Chip color="#2e7d53">"Lebensmittel"</Chip>
                <Chip>"Uncategorized"</Chip>
                <Badge>"12"</Badge>
                <Badge kind=BadgeKind::Accent>"live"</Badge>
                <Badge kind=BadgeKind::Success>"reconciled"</Badge>
                <Badge kind=BadgeKind::Danger>"missing"</Badge>
            </div>
            <Show when=move || shown.get()>
                <Callout title="No profiles yet" on_dismiss=move || shown.set(false)>
                    <p>"Add people to filter accounts by owner."</p>
                </Callout>
            </Show>
            <EmptyState icon=icondata::LuInbox title="Nothing to review.">
                <p class="secondary">"Every transaction has a category."</p>
            </EmptyState>
        </Card>
    }
}

#[component]
fn Rows() -> impl IntoView {
    let items: Vec<i64> = (0..10_000).collect();
    view! {
        <Card class="gallery-list">
            <VirtualList
                label="Transactions"
                items=Signal::stored(items)
                row_height=44
                key=|index| *index
                row=|index| {
                    view! {
                        <span class="ellipsis">{format!("Transaction {index}")}</span>
                        <span class="tabular">{format::money(index * -137)}</span>
                    }
                }
            />
        </Card>
    }
}
