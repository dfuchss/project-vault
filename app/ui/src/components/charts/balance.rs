//! The projected balance: a line from today over the next months, inside the band it may leave
//! with its uncertain part.

use super::axis::{AmountAxis, MonthAxis, gutter, round_ticks, scale_of};
use super::geometry::{AmountScale, Point, Slots, area_path, line_path, sign_runs};
use super::points::{PointTargets, PointText, PointTooltip, Reading};
use super::width::observe_width;
use crate::format;
use crate::i18n::{Language, dashboard, use_language};
use leptos::html;
use leptos::prelude::*;
use vault_protocol::BalancePoint;

const HEIGHT: f64 = 220.0;
const PLOT: (f64, f64) = (12.0, 172.0);
const MONTHS: f64 = 192.0;

/// `today_cents` is the balance the projection of `points` starts from.
#[component]
pub fn BalanceChart(
    #[prop(into)] today_cents: Signal<i64>,
    #[prop(into)] points: Signal<Vec<BalancePoint>>,
) -> impl IntoView {
    let language = use_language();
    let container = NodeRef::<html::Div>::new();
    let width = observe_width(container);
    let active = RwSignal::new(None);
    let chart = move || {
        let (points, language, width) = (points.get(), language.get(), width.get());
        if width <= 0.0 || points.is_empty() {
            return None;
        }
        let today_cents = today_cents.get();
        let balances = balances(today_cents, &points);
        let texts = point_texts(language, today_cents, &points);
        let ticks = ticks(&balances);
        let slots = Slots {
            left: gutter(language, &ticks),
            right: width,
            count: balances.len(),
        };
        let scale = scale_of(&ticks, PLOT.0, PLOT.1);
        let guide = move || {
            active.get().map(|index| {
                let x = slots.center(index);
                view! { <line class="chart-guide" x1=x x2=x y1=PLOT.0 y2=PLOT.1 /> }
            })
        };
        let months = points.iter().map(|point| point.month).collect();
        Some(view! {
            <svg width=width height=HEIGHT aria-hidden="true">
                <AmountAxis ticks scale slots language />
                {guide}
                <Projection balances scale slots active />
                <text class="chart-label" text-anchor="middle" x=slots.center(0) y=MONTHS>
                    {dashboard::now_label(language)}
                </text>
                <MonthAxis months first_slot=1 slots y=MONTHS language />
            </svg>
            <PointTargets
                label=move || dashboard::balance_chart(language)
                texts=texts.clone()
                slots
                active
            />
            <PointTooltip texts slots width active />
        })
    };
    view! {
        <div class="chart balance-chart" node_ref=container>
            {chart}
        </div>
    }
}

/// The expected, lowest and highest balance at one point in time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Balance {
    expected: i64,
    low: i64,
    high: i64,
}

/// Today, which is certain, and then the projected months.
fn balances(today_cents: i64, points: &[BalancePoint]) -> Vec<Balance> {
    let today = Balance {
        expected: today_cents,
        low: today_cents,
        high: today_cents,
    };
    let projected = points.iter().map(|point| Balance {
        expected: point.expected_cents,
        low: point.low_cents,
        high: point.high_cents,
    });
    std::iter::once(today).chain(projected).collect()
}

/// The amounts beside the chart. Zero is not forced into range: a balance far above it would
/// become a flat line.
fn ticks(balances: &[Balance]) -> Vec<i64> {
    let low = balances.iter().map(|balance| balance.low).min();
    let high = balances.iter().map(|balance| balance.high).max();
    round_ticks(low.unwrap_or_default(), high.unwrap_or_default(), 4)
}

fn point_texts(language: Language, today_cents: i64, points: &[BalancePoint]) -> Vec<PointText> {
    let reading = |name, cents, key| Reading {
        name,
        value: format::money(cents),
        key,
    };
    let expected = |cents| reading(dashboard::expected(language), cents, Some("balance"));
    let today = PointText {
        title: dashboard::today(language).to_owned(),
        readings: vec![reading(
            dashboard::net_worth(language),
            today_cents,
            Some("balance"),
        )],
    };
    let projected = points.iter().map(|point| {
        let mut readings = vec![expected(point.expected_cents)];
        if point.low_cents != point.high_cents {
            readings.push(reading(
                dashboard::highest(language),
                point.high_cents,
                None,
            ));
            readings.push(reading(dashboard::lowest(language), point.low_cents, None));
        }
        PointText {
            title: format::month(language, point.month),
            readings,
        }
    });
    std::iter::once(today).chain(projected).collect()
}

#[component]
fn Projection(
    balances: Vec<Balance>,
    scale: AmountScale,
    slots: Slots,
    active: RwSignal<Option<usize>>,
) -> impl IntoView {
    let line = |amount: fn(&Balance) -> i64| -> Vec<Point> {
        balances
            .iter()
            .enumerate()
            .map(|(index, balance)| Point {
                x: slots.center(index),
                y: scale.y(amount(balance)),
            })
            .collect()
    };
    let expected = line(|balance| balance.expected);
    let (high, low) = (line(|balance| balance.high), line(|balance| balance.low));
    // A balance below zero is a debt: that part of the line is red. Not clamped to the plot, so
    // that a zero out of range splits nothing.
    let zero = scale.y(0);
    let runs = sign_runs(&expected, zero)
        .into_iter()
        .map(|run| {
            let class = if run.is_negative {
                "chart-line negative"
            } else {
                "chart-line balance"
            };
            view! { <path class=class d=line_path(&run.points) /> }
        })
        .collect_view();
    let dots = expected
        .into_iter()
        .enumerate()
        .map(|(index, point)| {
            let class = if point.y > zero {
                "chart-dot negative"
            } else {
                "chart-dot balance"
            };
            let radius = move || {
                if active.get() == Some(index) {
                    6.0
                } else {
                    4.0
                }
            };
            view! { <circle class=class cx=point.x cy=point.y r=radius /> }
        })
        .collect_view();
    view! {
        <path class="chart-band" d=area_path(&high, &low) />
        <path class="chart-band-edge" d=line_path(&high) />
        <path class="chart-band-edge" d=line_path(&low) />
        {runs}
        {dots}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vault_protocol::CalendarMonth;

    fn projected(expected_cents: i64, spread: i64) -> BalancePoint {
        BalancePoint {
            month: CalendarMonth::new(2026, 8).unwrap(),
            fixed_income_cents: 0,
            fixed_expense_cents: 0,
            irregular_net_cents: 0,
            expected_cents,
            low_cents: expected_cents - spread,
            high_cents: expected_cents + spread,
        }
    }

    #[test]
    fn the_projection_starts_with_the_certain_balance_of_today() {
        let balances = balances(3_314_000, &[projected(3_322_000, 129_000)]);
        assert_eq!(balances[0].low, balances[0].high);
        assert_eq!(balances[1].expected, 3_322_000);
        // The scale holds the whole band but does not start at zero.
        let ticks = ticks(&balances);
        assert!(ticks[0] > 0 && ticks[0] <= 3_193_000, "{ticks:?}");
        assert!(ticks.last() >= Some(&3_451_000), "{ticks:?}");
    }

    #[test]
    fn a_range_is_named_only_where_there_is_one() {
        let points = [projected(100, 0), projected(100, 50)];
        let texts = point_texts(Language::En, 100, &points);
        let readings: Vec<_> = texts.iter().map(|text| text.readings.len()).collect();
        assert_eq!(readings, [1, 1, 3]);
        assert_eq!(texts[0].title, "Today");
    }
}
