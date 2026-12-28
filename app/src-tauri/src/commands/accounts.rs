//! Accounts and profiles.

use crate::error::CommandResult;
use crate::state::AppState;
use tauri::State;
use vault_protocol::{AccountOffer, AccountView, NewAccountInput, VaultOverview};

/// The banks and account types that can be added.
#[tauri::command(async)]
pub(crate) fn account_offers() -> Vec<AccountOffer> {
    vault_engine::account_offers()
}

#[tauri::command(async)]
pub(crate) fn overview(state: State<'_, AppState>) -> CommandResult<VaultOverview> {
    state.engine()?.overview()
}

#[tauri::command(async)]
pub(crate) fn account_view(
    state: State<'_, AppState>,
    account_id: String,
) -> CommandResult<AccountView> {
    state.engine()?.account_view(&account_id)
}

#[tauri::command(async)]
pub(crate) fn add_account(
    state: State<'_, AppState>,
    input: NewAccountInput,
) -> CommandResult<String> {
    state.engine()?.add_account(&input)
}

#[tauri::command(async)]
pub(crate) fn delete_account(state: State<'_, AppState>, account_id: String) -> CommandResult<()> {
    state.engine()?.delete_account(&account_id)
}

#[tauri::command(async)]
pub(crate) fn set_account_owners(
    state: State<'_, AppState>,
    account_id: String,
    profile_ids: Vec<String>,
) -> CommandResult<()> {
    state
        .engine()?
        .set_account_owners(&account_id, &profile_ids)
}

#[tauri::command(async)]
pub(crate) fn set_live_quotes(
    state: State<'_, AppState>,
    account_id: String,
    enabled: bool,
) -> CommandResult<()> {
    state.engine()?.set_live_quotes(&account_id, enabled)
}

#[tauri::command(async)]
pub(crate) fn add_profile(
    state: State<'_, AppState>,
    name: String,
    color: Option<String>,
) -> CommandResult<String> {
    state.engine()?.add_profile(&name, color.as_deref())
}

#[tauri::command(async)]
pub(crate) fn update_profile(
    state: State<'_, AppState>,
    profile_id: String,
    name: String,
    color: Option<String>,
) -> CommandResult<()> {
    state
        .engine()?
        .update_profile(&profile_id, &name, color.as_deref())
}

#[tauri::command(async)]
pub(crate) fn delete_profile(state: State<'_, AppState>, profile_id: String) -> CommandResult<()> {
    state.engine()?.delete_profile(&profile_id)
}
