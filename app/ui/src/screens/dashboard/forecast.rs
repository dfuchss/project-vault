//! The projected balance of the next six months. It uses the full history, whatever the period:
//! the spread of the variable spending means nothing for a few weeks.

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
                <p class="secondary chart-caption">{localized(texts::projected_balance_label)}</p>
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
    let figures = move || {
        let forecast = forecast.get();
        let language = language.get();
        let per_month = || texts::per_month(language).to_owned();
        let free = forecast.fixed_income_cents - forecast.fixed_expense_cents;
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
            (texts::free_income(language), free, per_month()),
        ];
        if let Some(variable) = forecast.variable {
            let spread = format::money(variable.std_dev_cents);
            figures.push((
                texts::variable_spending(language),
                variable.mean_cents,
                texts::variable_spread(language, &spread, variable.sample_months),
            ));
        }
        figures
    };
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
                <td>{format::money(point.low_cents)}</td>
                <td>{format::money(point.expected_cents)}</td>
                <td>{format::money(point.high_cents)}</td>
            </tr>
        }
    };
    view! {
        <details class="chart-table">
            <summary>{localized(texts::show_as_table)}</summary>
            <table>
                <thead>
                    <tr>
                        <th scope="col">{localized(texts::month_column)}</th>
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
    use vault_protocol::CalendarMonth;

    #[test]
    fn the_outcome_shows_the_sign_of_the_change() {
        let end = BalancePoint {
            month: CalendarMonth::new(2027, 1).unwrap(),
            expected_cents: 3_363_776,
            low_cents: 0,
            high_cents: 0,
        };
        assert_eq!(
            outcome_text(Language::En, end, 49_776),
            "≈ 33.637,76\u{a0}€ by January 2027 · +497,76\u{a0}€ over 6 months"
        );
        assert!(outcome_text(Language::De, end, -100).contains("· -1,00\u{a0}€"));
    }
}
