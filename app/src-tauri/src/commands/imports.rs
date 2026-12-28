//! Importing statements, and taking an import back.

use super::{in_background, report_to};
use crate::error::CommandResult;
use crate::state::AppState;
use std::path::PathBuf;
use tauri::{AppHandle, State};
use vault_protocol::{ImportOutcome, ImportReview};

#[tauri::command]
pub(crate) async fn review_import(
    app: AppHandle,
    state: State<'_, AppState>,
    account_id: String,
    paths: Vec<PathBuf>,
) -> CommandResult<ImportReview> {
    in_background(&state, move |engine| {
        engine.review_import(&account_id, &paths, &report_to(app))
    })
    .await
}

#[tauri::command]
pub(crate) async fn commit_import(
    app: AppHandle,
    state: State<'_, AppState>,
    review_id: u64,
) -> CommandResult<ImportOutcome> {
    in_background(&state, move |engine| {
        engine.commit_import(review_id, &report_to(app))
    })
    .await
}

#[tauri::command(async)]
pub(crate) fn delete_import(state: State<'_, AppState>, batch_id: String) -> CommandResult<()> {
    state.engine()?.delete_import(&batch_id)
}
