//! Rules, models, explanations and re-runs.

use super::{in_background, report_to};
use crate::error::CommandResult;
use crate::state::AppState;
use tauri::{AppHandle, State};
use vault_protocol::{
    BuiltInRule, ClassifierSettings, ExplainRequest, ExplanationView, RerunCounts, RerunOutcome,
    RerunScope, RuleInput, RulesView, WinningRule,
};

#[tauri::command(async)]
pub(crate) fn rules_view(state: State<'_, AppState>) -> CommandResult<RulesView> {
    state.engine()?.rules_view()
}

#[tauri::command(async)]
pub(crate) fn rules_without_counts(state: State<'_, AppState>) -> CommandResult<RulesView> {
    state.engine()?.rules_without_counts()
}

#[tauri::command(async)]
pub(crate) fn add_rule(state: State<'_, AppState>, rule: RuleInput) -> CommandResult<()> {
    state.engine()?.add_rule(&rule)
}

#[tauri::command(async)]
pub(crate) fn update_rule(
    state: State<'_, AppState>,
    rule_id: String,
    rule: RuleInput,
) -> CommandResult<()> {
    state.engine()?.update_rule(&rule_id, &rule)
}

#[tauri::command(async)]
pub(crate) fn delete_rule(state: State<'_, AppState>, rule_id: String) -> CommandResult<()> {
    state.engine()?.delete_rule(&rule_id)
}

#[tauri::command(async)]
pub(crate) fn restore_rule(state: State<'_, AppState>, rule: BuiltInRule) -> CommandResult<()> {
    state.engine()?.restore_rule(&rule)
}

#[tauri::command(async)]
pub(crate) fn test_rule(
    state: State<'_, AppState>,
    text: String,
) -> CommandResult<Option<WinningRule>> {
    state.engine()?.test_rule(&text)
}

#[tauri::command]
pub(crate) async fn explain(
    state: State<'_, AppState>,
    request: ExplainRequest,
) -> CommandResult<ExplanationView> {
    in_background(&state, move |engine| engine.explain(&request)).await
}

#[tauri::command(async)]
pub(crate) fn rerun_counts(state: State<'_, AppState>) -> CommandResult<RerunCounts> {
    state.engine()?.rerun_counts()
}

#[tauri::command]
pub(crate) async fn rerun_classification(
    app: AppHandle,
    state: State<'_, AppState>,
    scope: RerunScope,
) -> CommandResult<RerunOutcome> {
    in_background(&state, move |engine| {
        engine.rerun_classification(scope, &report_to(app))
    })
    .await
}

#[tauri::command(async)]
pub(crate) fn classifier_settings(state: State<'_, AppState>) -> CommandResult<ClassifierSettings> {
    state.engine()?.classifier_settings()
}

#[tauri::command(async)]
pub(crate) fn save_classifier_settings(
    state: State<'_, AppState>,
    settings: ClassifierSettings,
) -> CommandResult<()> {
    state.engine()?.save_classifier_settings(settings)
}

#[tauri::command]
pub(crate) async fn embedding_available(state: State<'_, AppState>) -> CommandResult<bool> {
    in_background(&state, move |engine| Ok(engine.embedding_available())).await
}
