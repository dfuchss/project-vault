//! The projected balance of the next six months. It uses the full history, whatever the period:
//! a few weeks say nothing about a usual month.

use super::{PanelHead, money_class};
use crate::components::card::Card;
use crate::components::charts::balance::BalanceChart;
use crate::components::icon::Icon;
use crate::format;
use crate::i18n::{Language, dashboard as texts, use_language};
use crate::state::localized;
use leptos::prelude::*;
use vault_protocol::{BalancePoint, BalanceProjection, ForecastView};

#[component]
pub(super) fn ForecastCard(net_worth: Memo<i64>, forecast: Memo<ForecastView>) -> impl IntoView {
    let language = use_language();
    let projection = Memo::new(move |_| forecast.with(|forecast| forecast.projection.clone()));
    let points = Memo::new(move |_| {
        projection.with(|projection| {
            projection
                .as_ref()
                .map_or_else(Vec::new, |projection| projection.points.clone())
        })
    });
    let is_projected = Memo::new(move |_| projection.with(Option::is_some));
    let has_range = move || {
        let irregular = forecast.with(|forecast| forecast.irregular);
        irregular.is_some_and(|irregular| irregular.std_dev_cents.is_some())
    };
    let caption = move || {
        if has_range() {
            texts::projected_balance_label(language.get())
        } else {
            texts::projected_balance_without_range(language.get())
        }
    };
    let outcome = move || {
        projection
            .get()
            .map(|projection| view! { <Outcome projection /> })
    };
    view! {
        <Card>
            <PanelHead title=Signal::derive(move || {
                texts::forecast_title(language.get()).to_owned()
            })>{localized(texts::forecast_window_note)}</PanelHead>
            <MonthlyFigures forecast />
            <Show
                when=move || is_projected.get()
                fallback=|| {
                    view! { <p class="secondary">{localized(texts::not_enough_forecast)}</p> }
                }
            >
                <p class="secondary chart-caption">{caption}</p>
                <BalanceChart today_cents=net_worth points />
                {outcome}
                <BalanceTable points />
            </Show>
        </Card>
    }
}

/// What the projection adds up every month.
#[component]
fn MonthlyFigures(forecast: Memo<ForecastView>) -> impl IntoView {
    let language = use_language();
    let figures = move || forecast.with(|forecast| monthly_figures(language.get(), forecast));
    view! {
        <dl class="figures">
            {move || {
                figures()
                    .into_iter()
                    .map(|(name, cents, note)| {
                        view! {
                            <div>
                                <dt>{name}</dt>
                                <dd>
                                    <strong class="tabular">{format::money(cents)}</strong>
                                    <span class="secondary">{note}</span>
                                </dd>
                            </div>
                        }
                    })
                    .collect_view()
            }}
        </dl>
    }
}

/// The name, amount and note of every figure. The last one is the sum of the others.
fn monthly_figures(
    language: Language,
    forecast: &ForecastView,
) -> Vec<(&'static str, i64, String)> {
    let per_month = || texts::per_month(language).to_owned();
    let mut figures = vec![
        (
            texts::fixed_income(language),
            forecast.fixed_income_cents,
            per_month(),
        ),
        (
            texts::fixed_costs(language),
            forecast.fixed_expense_cents,
            per_month(),
        ),
    ];
    if let Some(irregular) = forecast.irregular {
        let basis = texts::full_months(language, irregular.sample_months);
        figures.extend([
            (
                texts::irregular_income(language),
                irregular.income_cents,
                basis.clone(),
            ),
            (
                texts::variable_spending(language),
                irregular.expense_cents,
                basis,
            ),
        ]);
    }
    let spread = forecast
        .irregular
        .and_then(|irregular| irregular.std_dev_cents);
    figures.push((
        texts::typical_change(language),
        forecast.typical_change_cents(),
        spread.map_or_else(per_month, |spread| {
            texts::change_spread(language, &format::money(spread))
        }),
    ));
    figures
}

/// Where the balance ends up, in words.
#[component]
fn Outcome(projection: BalanceProjection) -> impl IntoView {
    let language = use_language();
    let change = projection.change_cents;
    let end = projection.points.last().copied();
    let text = move || end.map(|end| outcome_text(language.get(), end, change));
    let range = move || {
        let end = end.filter(|end| end.low_cents != end.high_cents)?;
        let (low, high) = (format::money(end.low_cents), format::money(end.high_cents));
        Some(texts::projected_range(language.get(), &low, &high))
    };
    view! {
        <p class=format!("outcome {}", money_class(change))>{text}</p>
        <p class="secondary tabular">{range}</p>
        {projection
            .may_fall_short
            .then(|| {
                view! {
                    <p class="shortfall">
                        <Icon icon=icondata::LuTriangleAlert />
                        {localized(texts::shortfall_warning)}
                    </p>
                }
            })}
    }
}

fn outcome_text(language: Language, end: BalancePoint, change_cents: i64) -> String {
    let sign = if change_cents >= 0 { "+" } else { "" };
    texts::projected_approx(
        language,
        &format::money(end.expected_cents),
        &format::month(language, end.month),
        &format!("{sign}{}", format::money(change_cents)),
    )
}

#[component]
fn BalanceTable(points: Memo<Vec<BalancePoint>>) -> impl IntoView {
    let language = use_language();
    let row = move |point: BalancePoint| {
        view! {
            <tr>
                <th scope="row">{move || format::month(language.get(), point.month)}</th>
                <td>{format::money(point.fixed_income_cents)}</td>
                <td>{format::money(point.fixed_expense_cents)}</td>
                <td>{format::money(point.irregular_net_cents)}</td>
                <td>{format::money(point.low_cents)}</td>
                <td>{format::money(point.expected_cents)}</td>
                <td>{format::money(point.high_cents)}</td>
            </tr>
        }
    };
    view! {
        <details class="chart-table forecast-table">
            <summary>{localized(texts::show_as_table)}</summary>
            <table>
                <thead>
                    <tr>
                        <th scope="col">{localized(texts::month_column)}</th>
                        <th scope="col">{localized(texts::fixed_income)}</th>
                        <th scope="col">{localized(texts::fixed_costs)}</th>
                        <th scope="col">{localized(texts::irregular_net)}</th>
                        <th scope="col">{localized(texts::lowest)}</th>
                        <th scope="col">{localized(texts::expected)}</th>
                        <th scope="col">{localized(texts::highest)}</th>
                    </tr>
                </thead>
                <tbody>{move || points.get().into_iter().map(row).collect_view()}</tbody>
            </table>
        </details>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vault_protocol::{CalendarMonth, IrregularEstimate};

    #[test]
    fn the_outcome_shows_the_sign_of_the_change() {
        let end = BalancePoint {
            month: CalendarMonth::new(2027, 1).unwrap(),
            fixed_income_cents: 0,
            fixed_expense_cents: 0,
            irregular_net_cents: 0,
            expected_cents: 3_363_776,
            low_cents: 0,
            high_cents: 0,
        };
        assert_eq!(
            outcome_text(Language::En, end, 49_776),
            "≈ 33.637,76\u{a0}€ by the end of January 2027 · +497,76\u{a0}€ from now"
        );
        assert!(outcome_text(Language::De, end, -100).contains("· -1,00\u{a0}€"));
    }

    #[test]
    fn the_figures_add_up_to_the_typical_change() {
        let mut forecast = ForecastView {
            fixed_income_cents: 300_000,
            fixed_expense_cents: 100_000,
            irregular: Some(IrregularEstimate {
                income_cents: 20_000,
                expense_cents: 150_000,
                std_dev_cents: Some(40_000),
                sample_months: 10,
            }),
            projection: None,
        };
        let figures = monthly_figures(Language::En, &forecast);
        let amounts: Vec<_> = figures.iter().map(|(_, cents, _)| *cents).collect();
        assert_eq!(amounts, [300_000, 100_000, 20_000, 150_000, 70_000]);
        assert_eq!(figures[4].2, "± 400,00\u{a0}€ per month");
        // Without a full month only the fixed items are known.
        forecast.irregular = None;
        let figures = monthly_figures(Language::En, &forecast);
        assert_eq!(figures.len(), 3);
        assert_eq!(
            (figures[2].1, figures[2].2.as_str()),
            (200_000, "per month")
        );
    }
}
