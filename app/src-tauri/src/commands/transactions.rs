//! Lists of transactions, their categories and the export.

use super::{in_background, report_to};
use crate::error::CommandResult;
use crate::state::AppState;
use std::path::PathBuf;
use tauri::{AppHandle, State};
use vault_protocol::{
    BulkAssignment, ClassificationOutcome, CorrectionOutcome, EXPORT_COLUMNS, TransactionDetails,
    TransactionRow,
};

#[tauri::command(async)]
pub(crate) fn transactions(
    state: State<'_, AppState>,
    profile_id: Option<String>,
) -> CommandResult<Vec<TransactionRow>> {
    state.engine()?.transactions(profile_id.as_deref())
}

#[tauri::command(async)]
pub(crate) fn review_inbox(
    state: State<'_, AppState>,
    profile_id: Option<String>,
) -> CommandResult<Vec<TransactionRow>> {
    state.engine()?.review_inbox(profile_id.as_deref())
}

#[tauri::command(async)]
pub(crate) fn transaction_details(
    state: State<'_, AppState>,
    transaction_id: String,
) -> CommandResult<TransactionDetails> {
    state.engine()?.transaction_details(&transaction_id)
}

#[tauri::command(async)]
pub(crate) fn propose_category(
    state: State<'_, AppState>,
    transaction_id: String,
    category_id: String,
) -> CommandResult<CorrectionOutcome> {
    state
        .engine()?
        .propose_category(&transaction_id, &category_id)
}

#[tauri::command(async)]
pub(crate) fn apply_to_one(
    state: State<'_, AppState>,
    transaction_id: String,
    category_id: String,
) -> CommandResult<()> {
    state.engine()?.apply_to_one(&transaction_id, &category_id)
}

#[tauri::command(async)]
pub(crate) fn apply_and_learn(
    state: State<'_, AppState>,
    transaction_id: String,
    category_id: String,
    keyword: Option<String>,
) -> CommandResult<()> {
    state
        .engine()?
        .apply_and_learn(&transaction_id, &category_id, keyword.as_deref())
}

#[tauri::command(async)]
pub(crate) fn count_keyword_matches(
    state: State<'_, AppState>,
    transaction_id: String,
    category_id: String,
    keyword: String,
) -> CommandResult<usize> {
    state
        .engine()?
        .count_keyword_matches(&transaction_id, &category_id, &keyword)
}

#[tauri::command(async)]
pub(crate) fn dismiss_suggestion(
    state: State<'_, AppState>,
    transaction_id: String,
) -> CommandResult<()> {
    state.engine()?.dismiss_suggestion(&transaction_id)
}

#[tauri::command(async)]
pub(crate) fn assign_category(
    state: State<'_, AppState>,
    transaction_ids: Vec<String>,
    category_id: String,
) -> CommandResult<BulkAssignment> {
    state
        .engine()?
        .assign_category(&transaction_ids, &category_id)
}

#[tauri::command(async)]
pub(crate) fn undo_assignment(
    state: State<'_, AppState>,
    assignment: BulkAssignment,
) -> CommandResult<()> {
    state.engine()?.undo_assignment(&assignment)
}

#[tauri::command(async)]
pub(crate) fn export_transactions(
    state: State<'_, AppState>,
    path: PathBuf,
    transaction_ids: Vec<String>,
    columns: [String; EXPORT_COLUMNS],
) -> CommandResult<()> {
    state
        .engine()?
        .export_transactions(&path, &transaction_ids, &columns)
}

#[tauri::command]
pub(crate) async fn classify_account(
    app: AppHandle,
    state: State<'_, AppState>,
    account_id: String,
) -> CommandResult<ClassificationOutcome> {
    in_background(&state, move |engine| {
        engine.classify_account(&account_id, &report_to(app))
    })
    .await
}
