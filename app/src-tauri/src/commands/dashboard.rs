//! The dashboard and the recurring series.

use crate::error::CommandResult;
use crate::state::AppState;
use tauri::State;
use vault_protocol::{DashboardView, ManualSeriesInput, Period, SeriesCandidate, TransactionRow};

#[tauri::command(async)]
pub(crate) fn dashboard(
    state: State<'_, AppState>,
    profile_id: Option<String>,
    period: Option<Period>,
) -> CommandResult<DashboardView> {
    state.engine()?.dashboard(profile_id.as_deref(), period)
}

#[tauri::command(async)]
pub(crate) fn spending_details(
    state: State<'_, AppState>,
    profile_id: Option<String>,
    period: Period,
    category_ids: Vec<Option<String>>,
) -> CommandResult<Vec<TransactionRow>> {
    state
        .engine()?
        .spending_details(profile_id.as_deref(), period, &category_ids)
}

#[tauri::command(async)]
pub(crate) fn series_candidates(
    state: State<'_, AppState>,
    profile_id: Option<String>,
) -> CommandResult<Vec<SeriesCandidate>> {
    state.engine()?.series_candidates(profile_id.as_deref())
}

#[tauri::command(async)]
pub(crate) fn rename_series(
    state: State<'_, AppState>,
    merchant_key: String,
    label: String,
) -> CommandResult<()> {
    state.engine()?.rename_series(&merchant_key, &label)
}

#[tauri::command(async)]
pub(crate) fn set_series_hidden(
    state: State<'_, AppState>,
    merchant_key: String,
    hidden: bool,
) -> CommandResult<()> {
    state.engine()?.set_series_hidden(&merchant_key, hidden)
}

#[tauri::command(async)]
pub(crate) fn reset_series(state: State<'_, AppState>, merchant_key: String) -> CommandResult<()> {
    state.engine()?.reset_series(&merchant_key)
}

#[tauri::command(async)]
pub(crate) fn add_manual_series(
    state: State<'_, AppState>,
    input: ManualSeriesInput,
) -> CommandResult<String> {
    state.engine()?.add_manual_series(&input)
}

#[tauri::command(async)]
pub(crate) fn update_manual_series(
    state: State<'_, AppState>,
    id: String,
    input: ManualSeriesInput,
) -> CommandResult<()> {
    state.engine()?.update_manual_series(&id, &input)
}

#[tauri::command(async)]
pub(crate) fn delete_manual_series(state: State<'_, AppState>, id: String) -> CommandResult<()> {
    state.engine()?.delete_manual_series(&id)
}
