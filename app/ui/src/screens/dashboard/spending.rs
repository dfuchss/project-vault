//! The spending by category: a ring and its legend, which open the transactions of a slice.

use super::PanelHead;
use super::spending_details::SpendingDetails;
use crate::components::card::Card;
use crate::components::charts::donut::{Donut, Slice};
use crate::format;
use crate::i18n::{Language, account_detail, dashboard as texts, use_language};
use crate::state::localized;
use crate::vault_data::VaultData;
use leptos::prelude::*;
use vault_protocol::{Period, SpendingSlice, VaultOverview};

/// The colours of what is no category.
const UNCATEGORIZED_COLOR: &str = "var(--outline)";
const OTHER_COLOR: &str = "var(--text-secondary)";

/// A slice as the ring, the legend and the details show it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct NamedSlice {
    pub name: String,
    pub color: String,
    pub slice: SpendingSlice,
}

#[component]
pub(super) fn SpendingCard(
    period: Memo<Period>,
    slices: Memo<Vec<SpendingSlice>>,
) -> impl IntoView {
    let vault = expect_context::<VaultData>();
    let language = use_language();
    let named = Memo::new(move |_| {
        vault.overview.with(|overview| {
            slices.with(|slices| {
                slices
                    .iter()
                    .map(|slice| named_slice(language.get(), overview.as_ref(), slice))
                    .collect::<Vec<_>>()
            })
        })
    });
    let details = RwSignal::new(None);
    let title = move || {
        let language = language.get();
        texts::spending_by_category(language, &texts::period_label(language, period.get()))
    };
    let is_empty = Memo::new(move |_| slices.with(Vec::is_empty));
    view! {
        <Card class="spending">
            <PanelHead title=Signal::derive(title)>
                <Show when=move || !is_empty.get()>{localized(texts::click_category_hint)}</Show>
            </PanelHead>
            <Show
                when=move || !is_empty.get()
                fallback=|| view! { <p class="secondary">{localized(texts::no_spending_yet)}</p> }
            >
                <Spending slices=named details />
            </Show>
        </Card>
        <SpendingDetails period slice=details />
    }
}

#[component]
fn Spending(slices: Memo<Vec<NamedSlice>>, details: RwSignal<Option<NamedSlice>>) -> impl IntoView {
    let highlighted = RwSignal::new(None);
    let open = Callback::new(move |index: usize| {
        details.set(slices.with_untracked(|slices| slices.get(index).cloned()));
    });
    let total = Memo::new(move |_| slices.with(|slices| total_cents(slices)));
    let ring = Signal::derive(move || {
        slices.with(|slices| {
            slices
                .iter()
                .map(|named| Slice {
                    amount_cents: named.slice.amount_cents,
                    color: named.color.clone(),
                })
                .collect::<Vec<_>>()
        })
    });
    view! {
        <div class="spending-body">
            <Donut slices=ring highlighted on_select=open>
                <span class="secondary">{localized(texts::total)}</span>
                <strong>{move || format::money(total.get())}</strong>
            </Donut>
            <ul class="legend">
                <For
                    each=move || 0..slices.with(Vec::len)
                    key=|index| *index
                    children=move |index| {
                        view! { <LegendRow index slices total highlighted on_select=open /> }
                    }
                />
            </ul>
        </div>
    }
}

/// A slice of the legend: its share as a number and, compared with the biggest, as a bar.
#[component]
fn LegendRow(
    index: usize,
    slices: Memo<Vec<NamedSlice>>,
    total: Memo<i64>,
    highlighted: RwSignal<Option<usize>>,
    on_select: Callback<usize>,
) -> impl IntoView {
    let slice = Memo::new(move |_| slices.with(|slices| slices.get(index).cloned()));
    let cents =
        move || slice.with(|slice| slice.as_ref().map_or(0, |named| named.slice.amount_cents));
    let biggest =
        move || slices.with(|slices| slices.first().map_or(0, |named| named.slice.amount_cents));
    let name = move || slice.with(|slice| slice.as_ref().map(|named| named.name.clone()));
    let color = move || slice.with(|slice| slice.as_ref().map(|named| named.color.clone()));
    let leave = move || highlighted.set(None);
    view! {
        <li>
            <button
                type="button"
                class="legend-row"
                class:highlighted=move || highlighted.get() == Some(index)
                style=("--mark-color", color)
                on:pointerenter=move |_| highlighted.set(Some(index))
                on:pointerleave=move |_| leave()
                on:focus=move |_| highlighted.set(Some(index))
                on:blur=move |_| leave()
                on:click=move |_| on_select.run(index)
            >
                <span class="legend-key" aria-hidden="true" />
                <span class="ellipsis">{name}</span>
                <span class="legend-share tabular">{move || share_text(cents(), total.get())}</span>
                <span class="legend-amount tabular">{move || format::money(cents())}</span>
                <span class="legend-track" aria-hidden="true">
                    <span style:width=move || format!("{}%", percent(cents(), biggest())) />
                </span>
            </button>
        </li>
    }
}

fn total_cents(slices: &[NamedSlice]) -> i64 {
    slices.iter().map(|named| named.slice.amount_cents).sum()
}

/// `part` of `whole` in whole percent, rounded.
fn percent(part: i64, whole: i64) -> i64 {
    if whole <= 0 {
        return 0;
    }
    let (part, whole) = (i128::from(part), i128::from(whole));
    i64::try_from((part * 200 + whole) / (whole * 2)).unwrap_or(0)
}

fn share_text(part: i64, whole: i64) -> String {
    match percent(part, whole) {
        0 => "<\u{a0}1\u{a0}%".to_owned(),
        percent => format!("{percent}\u{a0}%"),
    }
}

/// `overview` knows the categories; without it, a category goes without its name for a moment.
fn named_slice(
    language: Language,
    overview: Option<&VaultOverview>,
    slice: &SpendingSlice,
) -> NamedSlice {
    let category = match slice.category_ids.as_slice() {
        [Some(id)] => overview.and_then(|overview| overview.category(id)),
        _ => None,
    };
    let (name, color) = if slice.is_other() {
        let name = texts::other_categories(language, slice.category_ids.len());
        (name, OTHER_COLOR.to_owned())
    } else if let Some(category) = category {
        let color = category.color.clone();
        (
            category.name.clone(),
            color.unwrap_or_else(|| UNCATEGORIZED_COLOR.to_owned()),
        )
    } else {
        let name = account_detail::uncategorized(language).to_owned();
        (name, UNCATEGORIZED_COLOR.to_owned())
    };
    NamedSlice {
        name,
        color,
        slice: slice.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vault_protocol::{CategoryKind, CategoryView};

    #[test]
    fn slices_are_named_after_their_categories() {
        let overview = VaultOverview {
            categories: vec![CategoryView {
                id: "food".to_owned(),
                name: "Lebensmittel".to_owned(),
                kind: CategoryKind::Expense,
                color: Some("#43A047".to_owned()),
                enabled: true,
            }],
            ..VaultOverview::default()
        };
        let named = |ids: &[Option<&str>]| {
            let slice = SpendingSlice {
                category_ids: ids.iter().map(|id| id.map(str::to_owned)).collect(),
                amount_cents: 1,
            };
            let named = named_slice(Language::En, Some(&overview), &slice);
            (named.name, named.color)
        };
        let pair = |name: &str, color: &str| (name.to_owned(), color.to_owned());
        assert_eq!(named(&[Some("food")]), pair("Lebensmittel", "#43A047"));
        assert_eq!(named(&[None]), pair("Uncategorized", UNCATEGORIZED_COLOR));
        assert_eq!(
            named(&[Some("food"), None]),
            pair("Other (2 categories)", OTHER_COLOR)
        );
    }

    #[test]
    fn shares_are_rounded_but_never_vanish() {
        assert_eq!(share_text(875, 1000), "88\u{a0}%");
        assert_eq!(share_text(1, 1000), "<\u{a0}1\u{a0}%");
        assert_eq!(share_text(i64::MAX, i64::MAX), "100\u{a0}%");
        assert_eq!(percent(5, 0), 0);
    }
}
