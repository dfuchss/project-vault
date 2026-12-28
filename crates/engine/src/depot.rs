use vault_protocol::{CalendarDate, DepotSnapshot, DepotView, HoldingView, SnapshotEntry};
use vault_store::{Holding, Vault};

use crate::{
    Engine, EngineResult,
    convert::{calendar_date, civil_date},
    error::StepResult,
};

impl Engine {
    /// The holdings of a Depot on the day of one of its snapshots.
    pub fn depot_snapshot(
        &self,
        account_id: &str,
        date: CalendarDate,
    ) -> EngineResult<DepotSnapshot> {
        self.read(|vault| snapshot(vault, account_id, date))
    }
}

pub(crate) fn depot_view(vault: &Vault, account_id: &str) -> StepResult<DepotView> {
    let live = vault.live_valuation_dates(account_id)?;
    let snapshots: Vec<SnapshotEntry> = vault
        .valuation_dates(account_id)?
        .into_iter()
        .map(|date| SnapshotEntry {
            date: calendar_date(date),
            is_live: live.contains(&date),
        })
        .collect();
    let newest = snapshots
        .first()
        .map(|newest| snapshot(vault, account_id, newest.date))
        .transpose()?;
    Ok(DepotView { snapshots, newest })
}

fn snapshot(vault: &Vault, account_id: &str, date: CalendarDate) -> StepResult<DepotSnapshot> {
    let holdings = vault.holdings_for_valuation_date(account_id, civil_date(date))?;
    Ok(DepotSnapshot {
        date,
        total_cents: holdings
            .iter()
            .map(|holding| holding.market_value_cents)
            .sum(),
        holdings: holdings.into_iter().map(holding_view).collect(),
    })
}

fn holding_view(holding: Holding) -> HoldingView {
    HoldingView {
        name: holding.name,
        isin: holding.isin,
        wkn: holding.wkn,
        quantity: holding.quantity,
        price: holding.price_text,
        market_value_cents: holding.market_value_cents,
        quoted_at: holding.quote_at,
    }
}
