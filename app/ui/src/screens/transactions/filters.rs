//! The search field and the filters above the list.

use super::export::ExportButton;
use super::state::ListState;
use crate::components::button::{Button, ButtonKind};
use crate::components::fields::{AmountInput, DateInput};
use crate::components::icon::Icon;
use crate::components::search_field::SearchField;
use crate::components::select::{Choice, SelectPill};
use crate::format;
use crate::i18n::{account_detail, common, transactions, use_language};
use crate::state::localized;
use crate::vault_data::VaultData;
use leptos::prelude::*;
use vault_protocol::{
    CalendarDate, CalendarMonth, CategoryFilter, ListFilter, SortOrder, TransactionRow,
    has_reviewable, months_of,
};

/// The filters as set, and what of them applies.
#[derive(Clone, Copy)]
pub(super) struct Filters {
    pub search: RwSignal<String>,
    category: RwSignal<CategoryFilter>,
    month: RwSignal<Option<CalendarMonth>>,
    sort: RwSignal<SortOrder>,
    min: RwSignal<Option<i64>>,
    max: RwSignal<Option<i64>>,
    from: RwSignal<Option<CalendarDate>>,
    to: RwSignal<Option<CalendarDate>>,
    offers: Memo<Offers>,
    pub applied: Memo<ListFilter>,
}

/// Which filters the rows give a use to; the others are hidden. One that is set does not apply
/// while it is hidden, or it would leave an empty list without a visible reason.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Offers {
    /// Some rows have a suggestion.
    to_review: bool,
    /// Some rows have a category.
    category: bool,
    /// Newest first; empty if all rows are of one month.
    months: Vec<CalendarMonth>,
}

impl Offers {
    fn of(rows: &[TransactionRow]) -> Self {
        let mut months = months_of(rows);
        if months.len() < 2 {
            months.clear();
        }
        Self {
            to_review: has_reviewable(rows),
            category: rows.iter().any(|row| row.category_id.is_some()),
            months,
        }
    }

    fn category_filter(&self, set: CategoryFilter) -> CategoryFilter {
        match set {
            CategoryFilter::Category(_) if !self.category => CategoryFilter::All,
            other => other.or_uncategorized(self.to_review),
        }
    }
}

impl Filters {
    pub(super) fn new(rows: Memo<Vec<TransactionRow>>) -> Self {
        let offers = Memo::new(move |_| rows.with(|rows| Offers::of(rows)));
        let search = RwSignal::new(String::new());
        let category = RwSignal::new(CategoryFilter::All);
        let month = RwSignal::new(None);
        let sort = RwSignal::new(SortOrder::default());
        let [min, max] = [(); 2].map(|()| RwSignal::new(None::<i64>));
        let [from, to] = [(); 2].map(|()| RwSignal::new(None::<CalendarDate>));
        let applied = Memo::new(move |_| {
            let amount = |bound: RwSignal<Option<i64>>| bound.get().map_or_default(format::money);
            let date =
                |bound: RwSignal<Option<CalendarDate>>| bound.get().map_or_default(format::date);
            offers.with(|offers| ListFilter {
                search: search.get(),
                category: offers.category_filter(category.get()),
                month: month.get().filter(|month| offers.months.contains(month)),
                sort: sort.get(),
                min_amount: amount(min),
                max_amount: amount(max),
                from_date: date(from),
                to_date: date(to),
            })
        });
        Self {
            search,
            category,
            month,
            sort,
            min,
            max,
            from,
            to,
            offers,
            applied,
        }
    }

    fn has_range(self) -> bool {
        self.applied.with(ListFilter::has_range)
    }

    fn clear_range(self) {
        self.min.set(None);
        self.max.set(None);
        self.from.set(None);
        self.to.set(None);
    }

    /// Shows every row again. The order stays.
    pub(super) fn clear(self) {
        self.search.set(String::new());
        self.category.set(CategoryFilter::All);
        self.month.set(None);
        self.clear_range();
    }
}

/// The search, the export and the filters.
#[component]
pub(super) fn FilterBar() -> impl IntoView {
    let filters = expect_context::<ListState>().filters;
    let language = use_language();
    let range_open = RwSignal::new(false);
    let range_label = move || {
        if filters.has_range() {
            transactions::more_filters_active(language.get())
        } else {
            transactions::more_filters(language.get())
        }
    };
    view! {
        <div class="txn-search">
            <SearchField label=localized(account_detail::search_placeholder) value=filters.search />
            <button
                type="button"
                class="select-pill range-toggle"
                class:active=move || filters.has_range()
                aria-expanded=move || range_open.get().to_string()
                on:click=move |_| range_open.update(|open| *open = !*open)
            >
                <Icon icon=icondata::LuSlidersHorizontal />
                {range_label}
            </button>
            <ExportButton />
        </div>
        <div class="txn-filters" role="group" aria-label=localized(transactions::filter)>
            <CategoryFilters filters />
            <MonthFilter filters />
            <SortPill filters />
        </div>
        <Show when=move || range_open.get()>
            <RangeFilter filters />
        </Show>
    }
}

/// All, uncategorized, to review, or one category.
#[component]
fn CategoryFilters(filters: Filters) -> impl IntoView {
    let data = expect_context::<VaultData>();
    let applied = Memo::new(move |_| filters.applied.with(|applied| applied.category.clone()));
    let choices = Signal::derive(move || {
        data.overview.with(|overview| {
            let categories = overview.iter().flat_map(|overview| &overview.categories);
            categories
                .filter(|category| category.enabled)
                .map(|category| Choice {
                    value: category.id.clone(),
                    label: category.name.clone(),
                    color: category.color.clone(),
                })
                .collect::<Vec<_>>()
        })
    });
    let chosen = Signal::derive(move || match applied.get() {
        CategoryFilter::Category(id) => Some(id),
        _ => None,
    });
    let pill = move |value: CategoryFilter, label| {
        view! { <CategoryToggle value applied set=filters.category label=localized(label) /> }
    };
    view! {
        {pill(CategoryFilter::All, account_detail::filter_all)}
        {pill(CategoryFilter::Uncategorized, account_detail::filter_uncategorized)}
        <Show when=move || filters.offers.with(|offers| offers.to_review)>
            {pill(CategoryFilter::ToReview, account_detail::filter_to_review)}
        </Show>
        <Show when=move || filters.offers.with(|offers| offers.category)>
            <SelectPill
                label=localized(transactions::filter)
                placeholder=localized(account_detail::filter_category)
                bare=true
                choices
                value=chosen
                active=Signal::derive(move || chosen.with(Option::is_some))
                on_select=move |id| filters.category.set(CategoryFilter::Category(id))
            />
        </Show>
    }
}

#[component]
fn CategoryToggle(
    value: CategoryFilter,
    applied: Memo<CategoryFilter>,
    set: RwSignal<CategoryFilter>,
    label: impl Fn() -> &'static str + Send + 'static,
) -> impl IntoView {
    let own = value.clone();
    let is_on = Memo::new(move |_| applied.with(|applied| *applied == own));
    view! {
        <button
            type="button"
            class="select-pill toggle-pill"
            class:active=is_on
            aria-pressed=move || is_on.get().to_string()
            on:click=move |_| set.set(value.clone())
        >
            {label}
        </button>
    }
}

#[component]
fn MonthFilter(filters: Filters) -> impl IntoView {
    let language = use_language();
    let month = Memo::new(move |_| filters.applied.with(|applied| applied.month));
    let choices = Signal::derive(move || {
        let language = language.get();
        let any = Choice::new(None, account_detail::filter_any_time(language));
        let of = |month: &CalendarMonth| Choice::new(Some(*month), format::month(language, *month));
        let months = filters
            .offers
            .with(|offers| offers.months.iter().map(of).collect::<Vec<_>>());
        std::iter::once(any).chain(months).collect::<Vec<_>>()
    });
    view! {
        <Show when=move || filters.offers.with(|offers| !offers.months.is_empty())>
            <SelectPill
                label=localized(account_detail::period)
                bare=true
                choices
                value=Signal::derive(move || Some(month.get()))
                active=Signal::derive(move || month.get().is_some())
                on_select=move |month| filters.month.set(month)
            />
        </Show>
    }
}

#[component]
fn SortPill(filters: Filters) -> impl IntoView {
    let language = use_language();
    let choices = Signal::derive(move || {
        let language = language.get();
        SortOrder::ALL
            .map(|order| Choice::new(order, transactions::sort_label(language, order)))
            .to_vec()
    });
    let sort = filters.sort;
    view! {
        <SelectPill
            label=localized(transactions::sort_prefix)
            choices
            value=Signal::derive(move || Some(sort.get()))
            active=Signal::derive(move || sort.get() != SortOrder::default())
            on_select=move |order| sort.set(order)
        />
    }
}

/// The bounds of the amount, whatever its sign, and of the booking date.
#[component]
fn RangeFilter(filters: Filters) -> impl IntoView {
    view! {
        <div class="txn-range">
            <AmountInput
                label=localized(transactions::amount_from)
                value=filters.min
                placeholder=localized(transactions::min_placeholder)
            />
            <AmountInput
                label=localized(transactions::amount_to)
                value=filters.max
                placeholder=localized(transactions::max_placeholder)
            />
            <DateInput label=localized(transactions::date_from) value=filters.from />
            <DateInput label=localized(transactions::date_to) value=filters.to />
            <Button
                kind=ButtonKind::Quiet
                disabled=Signal::derive(move || !filters.has_range())
                on_click=move || filters.clear_range()
            >
                {localized(common::reset)}
            </Button>
        </div>
    }
}
