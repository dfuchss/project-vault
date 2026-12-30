//! The dashboard: totals and spending of a period, cash flow, recurring series and the forecast.

mod history;
mod series;

use vault_analytics::{
    DONUT_SLICES, Forecast, ForecastMonth, IncomeExpense, IrregularCashFlow, MonthlyFlow,
    displayed_income, donut_slices, forecast, income_expense, monthly_cashflow, monthly_fixed,
    months_with_data, spending_by_category, spending_rows, years_with_data,
};
use vault_protocol::{
    BalancePoint, BalanceProjection, CashFlow, DashboardView, ForecastView, IrregularEstimate,
    MonthTotals, Period, PeriodTotals, SpendingSlice, TransactionRow,
};

use crate::{
    Engine, EngineResult,
    convert::{analytics_period, calendar_month, protocol_period},
};
use history::History;

/// How many months the cash flow shows.
const CASH_FLOW_MONTHS: usize = 12;

impl Engine {
    /// The dashboard of a profile's accounts, or of all. Without a period, it is the latest month
    /// with transactions.
    pub fn dashboard(
        &self,
        profile_id: Option<&str>,
        period: Option<Period>,
    ) -> EngineResult<DashboardView> {
        let history = self.read(|vault| History::read(vault, profile_id))?;
        let today = self.today();
        let transactions = &history.transactions;
        let period = period.map_or_else(
            || vault_analytics::Period::initial(transactions),
            analytics_period,
        );
        let selected = || period.resolve(today).select(transactions);
        let series = history.series(today);
        Ok(DashboardView {
            period: protocol_period(period),
            years: years_with_data(transactions),
            months: months_with_data(transactions)
                .into_iter()
                .map(calendar_month)
                .collect(),
            totals: period_totals(&history, period, income_expense(selected())),
            spending: donut_slices(&spending_by_category(selected()), DONUT_SLICES)
                .into_iter()
                .map(|slice| SpendingSlice {
                    category_ids: slice.category_ids,
                    amount_cents: slice.amount_cents,
                })
                .collect(),
            cash_flow: cash_flow(&monthly_cashflow(transactions)),
            forecast: forecast_view(&history, &series, today),
            recurring: history.series_views(&series.listed),
            hidden_series: history.series_views(&series.hidden),
        })
    }

    /// The transactions behind slices of the spending donut, biggest first. Pass the `period` of
    /// the dashboard and the categories of the slice.
    pub fn spending_details(
        &self,
        profile_id: Option<&str>,
        period: Period,
        category_ids: &[Option<String>],
    ) -> EngineResult<Vec<TransactionRow>> {
        let history = self.read(|vault| History::read(vault, profile_id))?;
        let range = analytics_period(period).resolve(self.today());
        let spending = spending_rows(range.select(&history.transactions), category_ids);
        Ok(spending
            .into_iter()
            .filter_map(|transaction| history.row_of(transaction))
            .collect())
    }
}

fn period_totals(
    history: &History,
    period: vault_analytics::Period,
    totals: IncomeExpense,
) -> PeriodTotals {
    let income = displayed_income(&history.transactions, &period, totals);
    PeriodTotals {
        net_worth_cents: history.net_worth_cents,
        income_cents: income.income_cents,
        expense_cents: totals.expense_cents,
        net_cents: income.net_cents,
        is_income_expected: income.is_expected,
    }
}

fn cash_flow(months: &[MonthlyFlow]) -> CashFlow {
    let shown = months.len().saturating_sub(CASH_FLOW_MONTHS);
    let highest = |flow: &MonthlyFlow| flow.totals.income_cents.max(flow.totals.expense_cents);
    CashFlow {
        months: months[shown..].iter().map(month_totals).collect(),
        peak_cents: months.iter().map(highest).max().unwrap_or_default(),
    }
}

fn month_totals(flow: &MonthlyFlow) -> MonthTotals {
    MonthTotals {
        month: calendar_month(flow.month),
        income_cents: flow.totals.income_cents,
        expense_cents: flow.totals.expense_cents,
    }
}

fn forecast_view(
    history: &History,
    series: &history::Series,
    today: jiff::civil::Date,
) -> ForecastView {
    let fixed = monthly_fixed(&series.listed);
    let forecast = forecast(
        &history.transactions,
        &series.detected,
        &series.listed,
        history.net_worth_cents,
        today,
    );
    ForecastView {
        fixed_income_cents: fixed.income_cents,
        fixed_expense_cents: fixed.expense_cents,
        irregular: forecast.irregular.map(irregular_estimate),
        projection: (!forecast.months.is_empty()).then(|| projection_view(&forecast)),
    }
}

fn irregular_estimate(irregular: IrregularCashFlow) -> IrregularEstimate {
    IrregularEstimate {
        income_cents: irregular.totals.income_cents,
        expense_cents: irregular.totals.expense_cents,
        std_dev_cents: irregular.spread.map(|spread| spread.std_dev_cents),
        sample_months: irregular.sample_months,
    }
}

fn projection_view(forecast: &Forecast) -> BalanceProjection {
    BalanceProjection {
        points: forecast.months.iter().map(balance_point).collect(),
        change_cents: forecast.change_cents(),
        may_fall_short: forecast.may_fall_short(),
    }
}

fn balance_point(month: &ForecastMonth) -> BalancePoint {
    BalancePoint {
        month: calendar_month(month.month),
        fixed_income_cents: month.fixed.income_cents,
        fixed_expense_cents: month.fixed.expense_cents,
        irregular_net_cents: month.irregular_net_cents,
        expected_cents: month.expected_cents,
        low_cents: month.low_cents,
        high_cents: month.high_cents,
    }
}
