//! Depot snapshots and their live prices.

use crate::error::CommandResult;
use crate::state::AppState;
use tauri::State;
use vault_protocol::{CalendarDate, DepotSnapshot, QuoteRefresh};

/// The UI tests never reach the network.
#[cfg(feature = "ui-bridge")]
fn quote_provider() -> crate::demo::StubQuotes {
    crate::demo::StubQuotes
}

#[cfg(not(feature = "ui-bridge"))]
fn quote_provider() -> vault_quotes::BoerseFrankfurtQuoteProvider {
    vault_quotes::BoerseFrankfurtQuoteProvider::new()
}

#[tauri::command(async)]
pub(crate) fn depot_snapshot(
    state: State<'_, AppState>,
    account_id: String,
    date: CalendarDate,
) -> CommandResult<DepotSnapshot> {
    state.engine()?.depot_snapshot(&account_id, date)
}

#[tauri::command]
pub(crate) async fn refresh_quotes(
    state: State<'_, AppState>,
    account_id: String,
) -> CommandResult<QuoteRefresh> {
    let engine = state.engine()?;
    engine.refresh_quotes(&quote_provider(), &account_id).await
}
