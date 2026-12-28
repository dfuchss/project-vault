//! The period the totals and the spending cover.

use crate::components::button::{Button, ButtonKind};
use crate::components::dialog::{DialogActions, Modal};
use crate::components::fields::DateInput;
use crate::components::menu::MenuItem;
use crate::components::select::{Choice, SelectPill};
use crate::components::submission::DialogForm;
use crate::i18n::{Language, common, dashboard as texts, use_language};
use crate::state::localized;
use leptos::prelude::*;
use vault_protocol::{CalendarDate, CalendarMonth, DashboardView, Period};

/// Hidden without transactions, as there is nothing to choose between.
#[component]
pub(super) fn PeriodSelector(
    view: Memo<DashboardView>,
    on_select: Callback<Period>,
) -> impl IntoView {
    let language = use_language();
    let editing_range = RwSignal::new(false);
    let period = Memo::new(move |_| view.with(|view| view.period));
    let choices =
        Memo::new(move |_| view.with(|view| choices(language.get(), &view.years, &view.months)));
    let is_custom = Signal::derive(move || matches!(period.get(), Period::Custom { .. }));
    let is_empty = Memo::new(move |_| view.with(|view| view.months.is_empty()));
    view! {
        <Show when=move || !is_empty.get()>
            <SelectPill
                label=localized(texts::period)
                bare=true
                group=group
                choices
                value=Signal::derive(move || Some(period.get()))
                // A range, or a month without transactions, which is not among the choices.
                placeholder=move || texts::period_label(language.get(), period.get())
                active=Signal::derive(move || period.get() != Period::AllTime)
                on_select=move |period| on_select.run(period)
                extra=ChildrenFn::to_children(move || {
                    view! {
                        <MenuItem checked=is_custom on_select=move || editing_range.set(true)>
                            {localized(texts::custom_range)}
                        </MenuItem>
                    }
                })
            />
        </Show>
        <Modal
            open=editing_range
            on_close=move || editing_range.set(false)
            title=localized(texts::custom_range_title)
        >
            <CustomRange
                current=period.get_untracked()
                on_apply=Callback::new(move |period| {
                    editing_range.set(false);
                    on_select.run(period);
                })
                on_cancel=Callback::new(move |()| editing_range.set(false))
            />
        </Modal>
    }
}

/// Every period on offer but an own range, group by group.
fn choices(language: Language, years: &[i16], months: &[CalendarMonth]) -> Vec<Choice<Period>> {
    let fixed = [
        Period::AllTime,
        Period::Last3Months,
        Period::Last6Months,
        Period::Last12Months,
        Period::YearToDate,
    ];
    fixed
        .into_iter()
        .chain(years.iter().copied().map(Period::Year))
        .chain(months.iter().copied().map(Period::Month))
        .map(|period| Choice::new(period, texts::period_label(language, period)))
        .collect()
}

/// The menu separates the kinds of periods.
fn group(period: &Period) -> u8 {
    match period {
        Period::AllTime => 0,
        Period::Year(_) => 2,
        Period::Month(_) => 3,
        Period::Custom { .. } => 4,
        _ => 1,
    }
}

#[component]
fn CustomRange(
    current: Period,
    on_apply: Callback<Period>,
    on_cancel: Callback<()>,
) -> impl IntoView {
    let language = use_language();
    let (first, last) = match current {
        Period::Custom { from, to } => (from, to),
        _ => (None, None),
    };
    let (from, to) = (RwSignal::new(first), RwSignal::new(last));
    let (from_mistyped, to_mistyped) = (RwSignal::new(false), RwSignal::new(false));
    let range = move || {
        let is_valid = !from_mistyped.get() && !to_mistyped.get();
        is_valid
            .then(|| custom_range(from.get(), to.get()))
            .flatten()
    };
    // Says what will be shown, which matters if the days were typed the wrong way round.
    let preview = move || range().map(|period| texts::period_label(language.get(), period));
    let apply = move || {
        if let Some(period) = untrack(range) {
            on_apply.run(period);
        }
    };
    view! {
        <DialogForm on_submit=apply>
            <div class="date-range">
                <DateInput label=localized(texts::from_date_label) value=from mistyped=from_mistyped />
                <DateInput label=localized(texts::to_date_label) value=to mistyped=to_mistyped />
            </div>
            <p class="secondary" role="status">
                {move || {
                    preview().unwrap_or_else(|| texts::custom_range_hint(language.get()).to_owned())
                }}
            </p>
            <DialogActions>
                <Button on_click=move || on_cancel.run(())>{localized(common::cancel)}</Button>
                <Button
                    kind=ButtonKind::Primary
                    disabled=Signal::derive(move || range().is_none())
                    on_click=apply
                >
                    {localized(texts::apply)}
                </Button>
            </DialogActions>
        </DialogForm>
    }
}

/// The range between two days in either order. None without any: that would be all time, which
/// the menu offers.
fn custom_range(from: Option<CalendarDate>, to: Option<CalendarDate>) -> Option<Period> {
    match (from, to) {
        (None, None) => None,
        (Some(first), Some(last)) if first > last => Some(Period::Custom { from: to, to: from }),
        _ => Some(Period::Custom { from, to }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn periods_are_offered_group_by_group() {
        let month = |number| CalendarMonth::new(2026, number).unwrap();
        let choices = choices(Language::En, &[2026, 2025], &[month(7), month(6)]);
        let labels: Vec<_> = choices.iter().map(|choice| choice.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "All time",
                "Last 3 months",
                "Last 6 months",
                "Last 12 months",
                "Year to date",
                "2026",
                "2025",
                "July 2026",
                "June 2026",
            ]
        );
        assert!(choices.is_sorted_by_key(|choice| group(&choice.value)));
    }

    #[test]
    fn a_range_is_put_in_order_and_may_be_open() {
        let day = |number| CalendarDate::new(2026, 7, number);
        let range = |from, to| Some(Period::Custom { from, to });
        assert_eq!(custom_range(day(1), day(9)), range(day(1), day(9)));
        assert_eq!(custom_range(day(9), day(1)), range(day(1), day(9)));
        assert_eq!(custom_range(None, day(9)), range(None, day(9)));
        assert_eq!(custom_range(None, None), None);
    }
}
