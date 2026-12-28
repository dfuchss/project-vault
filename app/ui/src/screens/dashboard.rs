//! The overview: totals, spending, cash flow, recurring series and the forecast.

mod cash_flow;
mod data;
mod forecast;
mod manual_series;
mod period;
mod recurring;
mod series_dialog;
mod spending;
mod spending_details;
mod totals;

use crate::components::button::Button;
use crate::components::empty_state::EmptyState;
use crate::i18n::{common, dashboard as texts, main_screen};
use crate::state::localized;
use crate::vault_data::VaultData;
use data::DashboardData;
use leptos::prelude::*;
use vault_protocol::{DashboardView, Period};

/// What the screen has to show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Content {
    Loading,
    Failed,
    /// The vault has no account at all.
    NoAccounts,
    /// The chosen profile owns none.
    NoAccountsOfProfile,
    Panels,
}

#[component]
pub(crate) fn DashboardScreen() -> impl IntoView {
    let vault = expect_context::<VaultData>();
    let data = DashboardData::new(vault);
    let content = Memo::new(move |_| content(vault, data));
    move || match content.get() {
        Content::Loading => view! { <div class="dashboard" aria-busy="true" /> }.into_any(),
        Content::Failed => view! {
            <EmptyState icon=icondata::LuCircleAlert title=localized(texts::load_failed)>
                <Button on_click=move || data.retry()>{localized(texts::try_again)}</Button>
            </EmptyState>
        }
        .into_any(),
        Content::NoAccounts => view! {
            <EmptyState
                icon=icondata::LuLayoutDashboard
                title=localized(main_screen::add_account_to_start)
            />
        }
        .into_any(),
        Content::NoAccountsOfProfile => view! {
            <EmptyState
                icon=icondata::LuLayoutDashboard
                title=localized(common::no_accounts_for_profile_title)
            >
                <p>{localized(common::no_accounts_for_profile_body)}</p>
            </EmptyState>
        }
        .into_any(),
        Content::Panels => data
            .view
            .get_untracked()
            .map(|first| view! { <Panels data first /> })
            .into_any(),
    }
}

fn content(vault: VaultData, data: DashboardData) -> Content {
    let has_accounts = |profile: Option<&str>| {
        vault.overview.with(|overview| {
            overview
                .as_ref()
                .is_none_or(|overview| overview.accounts_of(profile).next().is_some())
        })
    };
    if !has_accounts(None) {
        Content::NoAccounts
    } else if !vault
        .profile
        .with(|profile| has_accounts(profile.as_deref()))
    {
        Content::NoAccountsOfProfile
    } else if data.view.with(Option::is_some) {
        Content::Panels
    } else if data.failed.get() {
        Content::Failed
    } else {
        Content::Loading
    }
}

/// The panels. They stay in place while new data arrives, and only those whose part of it
/// changed are drawn again. `first` is the data at the start.
#[component]
fn Panels(data: DashboardData, first: DashboardView) -> impl IntoView {
    let view = Memo::new(move |_| data.view.get().unwrap_or_else(|| first.clone()));
    let period = Memo::new(move |_| view.with(|view| view.period));
    let select = Callback::new(move |period: Period| data.period.set(Some(period)));
    view! {
        <div class="dashboard">
            <header class="dashboard-head">
                <h1>{localized(common::overview)}</h1>
                <period::PeriodSelector view on_select=select />
            </header>
            <totals::Totals totals=Memo::new(move |_| view.with(|view| view.totals)) />
            <div class="dashboard-panels">
                <spending::SpendingCard
                    period
                    slices=Memo::new(move |_| view.with(|view| view.spending.clone()))
                />
                <cash_flow::CashFlowCard
                    months=Memo::new(move |_| view.with(|view| view.cash_flow.months.clone()))
                    period
                    on_select=select
                />
                <recurring::RecurringCard
                    series=Memo::new(move |_| view.with(|view| view.recurring.clone()))
                    hidden=Memo::new(move |_| view.with(|view| view.hidden_series.clone()))
                />
                <forecast::ForecastCard
                    net_worth=Memo::new(move |_| view.with(|view| view.totals.net_worth_cents))
                    forecast=Memo::new(move |_| view.with(|view| view.forecast.clone()))
                />
            </div>
        </div>
    }
}

/// The head of a panel: its title, and a note or actions at the other end.
#[component]
fn PanelHead(#[prop(into)] title: Signal<String>, children: Children) -> impl IntoView {
    view! {
        <div class="panel-head">
            <h2>{title}</h2>
            <div class="panel-note">{children()}</div>
        </div>
    }
}

/// The class that colours an amount by its sign, which the text shows, too.
const fn money_class(cents: i64) -> &'static str {
    if cents < 0 {
        "tabular negative"
    } else {
        "tabular positive"
    }
}
