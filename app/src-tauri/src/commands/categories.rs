//! The category manager.

use crate::error::CommandResult;
use crate::state::AppState;
use tauri::State;
use vault_protocol::{CategoryInput, ManagedCategory};

#[tauri::command(async)]
pub(crate) fn managed_categories(
    state: State<'_, AppState>,
) -> CommandResult<Vec<ManagedCategory>> {
    state.engine()?.managed_categories()
}

#[tauri::command(async)]
pub(crate) fn add_category(
    state: State<'_, AppState>,
    input: CategoryInput,
) -> CommandResult<String> {
    state.engine()?.add_category(&input)
}

#[tauri::command(async)]
pub(crate) fn update_category(
    state: State<'_, AppState>,
    category_id: String,
    input: CategoryInput,
) -> CommandResult<()> {
    state.engine()?.update_category(&category_id, &input)
}

#[tauri::command(async)]
pub(crate) fn delete_category(
    state: State<'_, AppState>,
    category_id: String,
) -> CommandResult<()> {
    state.engine()?.delete_category(&category_id)
}

#[tauri::command(async)]
pub(crate) fn set_category_enabled(
    state: State<'_, AppState>,
    category_id: String,
    enabled: bool,
) -> CommandResult<()> {
    state.engine()?.set_category_enabled(&category_id, enabled)
}
