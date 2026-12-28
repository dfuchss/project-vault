//! The axes: round amounts beside the drawing and months below it.

use super::geometry::{AmountScale, Slots, count};
use crate::format;
use crate::i18n::Language;
use leptos::prelude::*;
use vault_protocol::CalendarMonth;

/// Euros from which the labels count in millions.
const MILLION: i64 = 1_000_000;

/// Round amounts in cents that enclose `low` to `high`, with about `intervals` steps between
/// them. There are at least two, so that they always span a range.
pub(super) fn round_ticks(low: i64, high: i64, intervals: i64) -> Vec<i64> {
    let step = round_step(high.saturating_sub(low) / intervals.max(1));
    let first = low.div_euclid(step).saturating_mul(step);
    let mut ticks = vec![first];
    let mut last = first;
    while last < high || ticks.len() < 2 {
        let next = last.saturating_add(step);
        // Only at the end of the number range.
        if next == last {
            break;
        }
        ticks.push(next);
        last = next;
    }
    ticks
}

/// The smallest of 1 €, 2 €, 5 €, 10 €, 20 €, … that is at least `least` cents.
fn round_step(least: i64) -> i64 {
    let mut unit = 100_i64;
    loop {
        for factor in [1, 2, 5] {
            let step = unit.saturating_mul(factor);
            if step >= least {
                return step;
            }
        }
        unit = unit.saturating_mul(10);
    }
}

/// The scale the `ticks` span between the heights `top` and `bottom`.
pub(super) fn scale_of(ticks: &[i64], top: f64, bottom: f64) -> AmountScale {
    AmountScale {
        low: ticks.first().copied().unwrap_or_default(),
        high: ticks.last().copied().unwrap_or_default(),
        top,
        bottom,
    }
}

/// A round amount without cents: "2.500 €", from a million on "1,5 Mio. €".
fn tick_label(language: Language, cents: i64) -> String {
    let euros = cents / 100;
    let whole = |number: i64| {
        let text = format::money(number.saturating_mul(100));
        text.split(',').next().unwrap_or_default().to_owned()
    };
    if euros.abs() < MILLION {
        return format!("{}\u{a0}€", whole(euros));
    }
    let sign = if euros < 0 { "-" } else { "" };
    let hundredths = euros.abs() % MILLION / (MILLION / 100);
    let decimals = format!(",{hundredths:02}");
    let decimals = decimals.trim_end_matches('0').trim_end_matches(',');
    let millions = whole(euros.abs() / MILLION);
    let unit = language.pick("m", "Mio.");
    format!("{sign}{millions}{decimals}\u{a0}{unit}\u{a0}€")
}

/// How much room the labels of `ticks` need beside the drawing.
pub(super) fn gutter(language: Language, ticks: &[i64]) -> f64 {
    const CHARACTER: f64 = 6.3;
    const GAP: f64 = 10.0;
    let longest = ticks
        .iter()
        .map(|&cents| tick_label(language, cents).chars().count())
        .max();
    count(longest.unwrap_or_default()) * CHARACTER + GAP
}

/// "Jul" for July.
pub(super) fn short_month(language: Language, month: CalendarMonth) -> String {
    format::month(language, month).chars().take(3).collect()
}

/// The year below a month: only where it changes, so that it does not repeat twelve times.
fn year_label(months: &[CalendarMonth], index: usize) -> Option<i16> {
    let year = months.get(index)?.year();
    let previous = index.checked_sub(1).and_then(|before| months.get(before));
    previous
        .is_none_or(|before| before.year() != year)
        .then_some(year)
}

/// The grid lines at `ticks` with their amounts; the zero line stands out.
#[component]
pub(super) fn AmountAxis(
    ticks: Vec<i64>,
    scale: AmountScale,
    slots: Slots,
    language: Language,
) -> impl IntoView {
    ticks
        .into_iter()
        .map(|cents| {
            let y = scale.y(cents);
            view! {
                <line
                    class="chart-grid"
                    class:zero=cents == 0
                    x1=slots.left
                    x2=slots.right
                    y1=y
                    y2=y
                />
                <text class="chart-label" text-anchor="end" x=slots.left - 8.0 y=y + 3.5>
                    {tick_label(language, cents)}
                </text>
            }
        })
        .collect_view()
}

/// The months below the slots from `first_slot` on, `y` being the line of their names. The
/// `marked` one is bold.
#[component]
pub(super) fn MonthAxis(
    months: Vec<CalendarMonth>,
    #[prop(default = 0)] first_slot: usize,
    slots: Slots,
    y: f64,
    language: Language,
    #[prop(into, optional)] marked: Signal<Option<usize>>,
) -> impl IntoView {
    const LINE: f64 = 14.0;
    (0..months.len())
        .map(|index| {
            let x = slots.center(index + first_slot);
            view! {
                <text
                    class="chart-label"
                    class:marked=move || marked.get() == Some(index)
                    text-anchor="middle"
                    x=x
                    y=y
                >
                    {short_month(language, months[index])}
                </text>
                {year_label(&months, index)
                    .map(|year| {
                        view! {
                            <text class="chart-label" text-anchor="middle" x=x y=y + LINE>
                                {year}
                            </text>
                        }
                    })}
            }
        })
        .collect_view()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticks_are_round_and_enclose_the_amounts() {
        for (low, high, expected) in [
            (0, 328_000, vec![0, 200_000, 400_000]),
            (
                -45_000,
                210_000,
                vec![-100_000, 0, 100_000, 200_000, 300_000],
            ),
            (0, 0, vec![0, 100]),
            (3_046_082, 3_681_470, vec![3_000_000, 3_500_000, 4_000_000]),
        ] {
            assert_eq!(round_ticks(low, high, 3), expected, "{low} to {high}");
        }
    }

    #[test]
    fn ticks_survive_the_ends_of_the_number_range() {
        let ticks = round_ticks(i64::MIN, i64::MAX, 3);
        assert!(ticks.len() >= 2 && ticks.len() < 10, "{ticks:?}");
        assert!(ticks.is_sorted());
    }

    #[test]
    fn labels_leave_out_cents_and_shorten_millions() {
        let label = |cents| tick_label(Language::De, cents);
        assert_eq!(label(0), "0\u{a0}€");
        assert_eq!(label(-250_000), "-2.500\u{a0}€");
        assert_eq!(label(99_999_900), "999.999\u{a0}€");
        assert_eq!(label(150_000_000), "1,5\u{a0}Mio.\u{a0}€");
        assert_eq!(label(-200_000_000), "-2\u{a0}Mio.\u{a0}€");
        assert_eq!(label(200_500_000_000), "2.005\u{a0}Mio.\u{a0}€");
        assert_eq!(tick_label(Language::En, 105_000_000), "1,05\u{a0}m\u{a0}€");
    }

    #[test]
    fn a_year_is_named_only_where_it_changes() {
        let months = [(2025, 11), (2025, 12), (2026, 1)]
            .map(|(year, month)| CalendarMonth::new(year, month).unwrap());
        let labels: Vec<_> = (0..4).map(|index| year_label(&months, index)).collect();
        assert_eq!(labels, [Some(2025), None, Some(2026), None]);
        assert_eq!(short_month(Language::De, months[1]), "Dez");
    }
}
