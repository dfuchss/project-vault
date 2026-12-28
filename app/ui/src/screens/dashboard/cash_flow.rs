//! The cash flow of the last twelve months, whatever the period: a single month would leave no
//! trend to see.

use super::{PanelHead, money_class};
use crate::components::card::Card;
use crate::components::charts::cash_flow::CashFlowChart;
use crate::format;
use crate::i18n::{dashboard as texts, use_language};
use crate::state::localized;
use leptos::prelude::*;
use vault_protocol::{CalendarMonth, MonthTotals, Period};

/// A click on a month chooses it as the period.
#[component]
pub(super) fn CashFlowCard(
    months: Memo<Vec<MonthTotals>>,
    period: Memo<Period>,
    on_select: Callback<Period>,
) -> impl IntoView {
    let language = use_language();
    let selected = Signal::derive(move || match period.get() {
        Period::Month(month) => Some(month),
        _ => None,
    });
    let select = Callback::new(move |month: CalendarMonth| on_select.run(Period::Month(month)));
    let is_empty = Memo::new(move |_| months.with(Vec::is_empty));
    view! {
        <Card>
            <PanelHead title=Signal::derive(move || {
                texts::monthly_cash_flow(language.get()).to_owned()
            })>{localized(texts::trailing_window_note)}</PanelHead>
            <Show
                when=move || !is_empty.get()
                fallback=|| {
                    view! {
                        <p class="secondary">{localized(texts::no_transactions_yet_import)}</p>
                    }
                }
            >
                <CashFlowChart months selected on_select=select />
                <CashFlowTable months />
            </Show>
        </Card>
    }
}

#[component]
fn CashFlowTable(months: Memo<Vec<MonthTotals>>) -> impl IntoView {
    let language = use_language();
    let row = move |totals: MonthTotals| {
        let net = totals.net_cents();
        view! {
            <tr>
                <th scope="row">{move || format::month(language.get(), totals.month)}</th>
                <td>{format::money(totals.income_cents)}</td>
                <td>{format::money(totals.expense_cents)}</td>
                <td class=money_class(net)>{format::money(net)}</td>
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
                        <th scope="col">{localized(texts::income)}</th>
                        <th scope="col">{localized(texts::expense)}</th>
                        <th scope="col">{localized(texts::net)}</th>
                    </tr>
                </thead>
                <tbody>{move || months.get().into_iter().map(row).collect_view()}</tbody>
            </table>
        </details>
    }
}
