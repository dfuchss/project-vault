//! The monthly cash flow: the net trend as a line above income and expenses as columns, which
//! share the months.

use super::axis::{AmountAxis, MonthAxis, gutter, round_ticks, scale_of};
use super::geometry::{AmountScale, Point, Slots, column_path, line_path, sign_runs};
use super::points::{PointTargets, PointText, PointTooltip, Reading};
use super::width::observe_width;
use crate::components::unique_id;
use crate::format;
use crate::i18n::{Language, dashboard, use_language};
use leptos::html;
use leptos::prelude::*;
use vault_protocol::{CalendarMonth, MonthTotals};

/// The heights of the drawing: the panel of the trend, the panel of the columns and the months.
const HEIGHT: f64 = 330.0;
const TREND: (f64, f64) = (28.0, 116.0);
const COLUMNS: (f64, f64) = (160.0, 288.0);
const MONTHS: f64 = 306.0;
/// The baselines of the panels' titles.
const TREND_TITLE: f64 = 12.0;
const COLUMNS_TITLE: f64 = 144.0;

/// `selected` is the month the user looks at; `on_select` gets the one that is clicked.
#[component]
pub fn CashFlowChart(
    #[prop(into)] months: Signal<Vec<MonthTotals>>,
    #[prop(into)] selected: Signal<Option<CalendarMonth>>,
    #[prop(into)] on_select: Callback<CalendarMonth>,
) -> impl IntoView {
    let language = use_language();
    let container = NodeRef::<html::Div>::new();
    let width = observe_width(container);
    let active = RwSignal::new(None);
    let selected_index = Memo::new(move |_| {
        let selected = selected.get()?;
        months.with(|months| months.iter().position(|totals| totals.month == selected))
    });
    let select = Callback::new(move |index: usize| {
        if let Some(totals) = months.with_untracked(|months| months.get(index).copied()) {
            on_select.run(totals.month);
        }
    });
    let chart = move || {
        let months = months.get();
        let language = language.get();
        if width.get() <= 0.0 || months.is_empty() {
            return None;
        }
        let layout = Layout::new(&months, width.get(), language);
        let slots = layout.slots;
        let texts: Vec<_> = months
            .iter()
            .map(|month| point_text(language, month))
            .collect();
        Some(view! {
            <Drawing months layout language active selected=selected_index />
            <PointTargets
                label=move || dashboard::cash_flow_chart(language)
                texts=texts.clone()
                slots
                active
                selected=selected_index
                on_select=select
            />
            <PointTooltip texts slots width=width.get() active />
        })
    };
    view! {
        <div class="chart cash-flow-chart" node_ref=container>
            {chart}
        </div>
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Layout {
    width: f64,
    slots: Slots,
    trend_ticks: Vec<i64>,
    column_ticks: Vec<i64>,
}

impl Layout {
    fn new(months: &[MonthTotals], width: f64, language: Language) -> Self {
        let nets = || months.iter().map(MonthTotals::net_cents);
        let most = |amount: fn(&MonthTotals) -> i64| months.iter().map(amount).max().unwrap_or(0);
        // Zero is always in range: the sign is what both panels are about.
        let trend_ticks = round_ticks(
            nets().min().unwrap_or(0).min(0),
            nets().max().unwrap_or(0).max(0),
            2,
        );
        let column_ticks = round_ticks(
            -most(|month| month.expense_cents).max(0),
            most(|month| month.income_cents).max(0),
            4,
        );
        let left = gutter(language, &trend_ticks).max(gutter(language, &column_ticks));
        Self {
            width,
            slots: Slots {
                left,
                right: width,
                count: months.len(),
            },
            trend_ticks,
            column_ticks,
        }
    }

    fn trend(&self) -> AmountScale {
        scale_of(&self.trend_ticks, TREND.0, TREND.1)
    }

    fn columns(&self) -> AmountScale {
        scale_of(&self.column_ticks, COLUMNS.0, COLUMNS.1)
    }

    /// The left edge and the width of a month's columns: thin, in the middle of the slot.
    fn column(&self, index: usize) -> (f64, f64) {
        let width = (self.slots.width() * 0.5).min(24.0);
        (self.slots.center(index) - width / 2.0, width)
    }
}

fn point_text(language: Language, month: &MonthTotals) -> PointText {
    let reading = |name, cents, key| Reading {
        name,
        value: format::money(cents),
        key,
    };
    PointText {
        title: format::month(language, month.month),
        readings: vec![
            reading(
                dashboard::income(language),
                month.income_cents,
                Some("income"),
            ),
            reading(
                dashboard::expense(language),
                month.expense_cents,
                Some("expense"),
            ),
            reading(dashboard::net(language), month.net_cents(), None),
        ],
    }
}

#[component]
fn Drawing(
    months: Vec<MonthTotals>,
    layout: Layout,
    language: Language,
    active: RwSignal<Option<usize>>,
    selected: Memo<Option<usize>>,
) -> impl IntoView {
    let slots = layout.slots;
    let names: Vec<_> = months.iter().map(|month| month.month).collect();
    let (trend, columns) = (layout.trend(), layout.columns());
    let guide = move || {
        active.get().map(|index| {
            let x = slots.center(index);
            view! { <line class="chart-guide" x1=x x2=x y1=TREND.0 y2=COLUMNS.1 /> }
        })
    };
    let mark = move || {
        selected.get().map(|index| {
            view! {
                <rect
                    class="chart-selection"
                    x=slots.start(index)
                    width=slots.width()
                    y=TREND.0 - 6.0
                    height=HEIGHT - TREND.0 + 6.0
                    rx=8
                />
            }
        })
    };
    view! {
        <svg width=layout.width height=HEIGHT aria-hidden="true">
            {mark}
            <text class="chart-title" x=0 y=TREND_TITLE>
                {dashboard::net_trend(language)}
            </text>
            <AmountAxis ticks=layout.trend_ticks.clone() scale=trend slots language />
            <Legend language />
            <AmountAxis ticks=layout.column_ticks.clone() scale=columns slots language />
            {guide}
            <Trend months=months.clone() scale=trend slots active />
            <Columns months layout=layout.clone() />
            <MonthAxis months=names slots y=MONTHS language marked=selected />
        </svg>
    }
}

/// The title of the columns' panel, which tells their colours apart.
#[component]
fn Legend(language: Language) -> impl IntoView {
    const KEY: f64 = 10.0;
    const ENTRY: f64 = 90.0;
    let entries = [
        ("chart-column income", dashboard::income(language)),
        ("chart-column expense", dashboard::expense(language)),
    ];
    entries
        .into_iter()
        .zip([0.0, ENTRY])
        .map(|((class, name), x)| {
            view! {
                <rect class=class x=x y=COLUMNS_TITLE - KEY + 1.0 width=KEY height=KEY rx=3 />
                <text class="chart-title" x=x + KEY + 6.0 y=COLUMNS_TITLE>
                    {name}
                </text>
            }
        })
        .collect_view()
}

/// The net amounts: green above zero, red below, fading out towards the zero line.
#[component]
fn Trend(
    months: Vec<MonthTotals>,
    scale: AmountScale,
    slots: Slots,
    active: RwSignal<Option<usize>>,
) -> impl IntoView {
    let zero = scale.zero();
    let points: Vec<Point> = months
        .iter()
        .enumerate()
        .map(|(index, month)| Point {
            x: slots.center(index),
            y: scale.y(month.net_cents()),
        })
        .collect();
    let (above, below) = (unique_id("above"), unique_id("below"));
    let runs = sign_runs(&points, zero)
        .into_iter()
        .map(|run| {
            let (class, fill) = if run.is_negative {
                ("chart-line negative", &below)
            } else {
                ("chart-line positive", &above)
            };
            view! {
                <path fill=format!("url(#{fill})") d=run.area(zero) />
                <path class=class d=line_path(&run.points) />
            }
        })
        .collect_view();
    let dots = points
        .into_iter()
        .enumerate()
        .map(|(index, point)| {
            let class = if point.y > zero {
                "chart-dot negative"
            } else {
                "chart-dot positive"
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
        <defs>
            <FadingFill id=above.clone() class="positive" from=scale.top to=zero />
            <FadingFill id=below.clone() class="negative" from=scale.bottom to=zero />
        </defs>
        {runs}
        {dots}
    }
}

/// A fill that is strongest at the height `from` and gone at `to`.
#[component]
fn FadingFill(id: String, class: &'static str, from: f64, to: f64) -> impl IntoView {
    let stop = format!("chart-stop {class}");
    view! {
        <linearGradient id=id gradientUnits="userSpaceOnUse" x1=0 x2=0 y1=from y2=to>
            <stop class=stop.clone() offset=0 stop-opacity=0.38 />
            <stop class=stop offset=1 stop-opacity=0 />
        </linearGradient>
    }
}

/// Income upwards and expenses downwards from the same line, so that the direction tells them
/// apart as well as the colour.
#[component]
fn Columns(months: Vec<MonthTotals>, layout: Layout) -> impl IntoView {
    let scale = layout.columns();
    let zero = scale.zero();
    months
        .into_iter()
        .enumerate()
        .map(|(index, month)| {
            let (left, width) = layout.column(index);
            let income = column_path(left, width, zero, scale.y(month.income_cents));
            let expense = column_path(left, width, zero, scale.y(-month.expense_cents));
            view! {
                <path class="chart-column income" d=income />
                <path class="chart-column expense" d=expense />
            }
        })
        .collect_view()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn month(number: i8, income_cents: i64, expense_cents: i64) -> MonthTotals {
        MonthTotals {
            month: CalendarMonth::new(2026, number).unwrap(),
            income_cents,
            expense_cents,
        }
    }

    #[test]
    fn both_panels_hold_their_amounts_and_zero() {
        let months = [month(6, 328_000, 145_239), month(7, 0, 90_000)];
        let layout = Layout::new(&months, 640.0, Language::De);
        assert_eq!(layout.trend_ticks, [-200_000, 0, 200_000]);
        assert_eq!(layout.column_ticks, [-200_000, 0, 200_000, 400_000]);
        assert!(layout.trend().zero() > TREND.0 && layout.trend().zero() < TREND.1);
        assert!(layout.columns().y(328_000) > COLUMNS.0);
        // The columns stand in the middle of their month.
        let (left, width) = layout.column(1);
        assert!((left + width / 2.0 - layout.slots.center(1)).abs() < 1e-9);
        assert!(layout.slots.left > 40.0);
    }

    #[test]
    fn months_without_spending_need_no_room_below_zero() {
        let layout = Layout::new(&[month(7, 100_000, 0)], 640.0, Language::En);
        assert_eq!(layout.column_ticks.first(), Some(&0));
    }

    #[test]
    fn a_point_names_the_month_and_its_three_amounts() {
        let text = point_text(Language::En, &month(7, 328_000, 145_239));
        assert_eq!(text.title, "July 2026");
        let values: Vec<_> = text
            .readings
            .iter()
            .map(|reading| reading.value.as_str())
            .collect();
        assert_eq!(
            values,
            ["3.280,00\u{a0}€", "1.452,39\u{a0}€", "1.827,61\u{a0}€"]
        );
    }
}
