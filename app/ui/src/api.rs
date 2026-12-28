//! The commands of the backend (`app/src-tauri/src`). To add one, list it in the [`commands!`]
//! block below; its Rust signature is the call. The types are those of `vault-protocol`.

use crate::tauri::commands;
use vault_protocol::{
    AccountOffer, AccountView, BuiltInRule, BulkAssignment, CalendarDate, CategoryInput,
    ClassificationOutcome, ClassifierSettings, CommandError, CorrectionOutcome, DashboardView,
    DepotSnapshot, EXPORT_COLUMNS, ExplainRequest, ExplanationView, ImportOutcome, ImportReview,
    ManagedCategory, ManualSeriesInput, NewAccountInput, Period, QuoteRefresh, RerunCounts,
    RerunOutcome, RerunScope, RuleInput, RulesView, SeriesCandidate, TransactionDetails,
    TransactionRow, VaultOverview, WinningRule,
};
pub use vault_protocol::{Hint, Language, OpenVault, RecentVault, Settings, Theme};

/// Why a call failed, worded by [`call_error`](crate::i18n::errors::call_error).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallError {
    /// The command says why.
    Command(CommandError),
    /// The call itself failed, which is a mistake in the app.
    Unexpected(String),
}

commands! {
    // The settings and the vault file.
    pub fn settings() -> Settings;
    pub fn set_theme(theme: Theme) -> ();
    pub fn set_language(language: Language) -> ();
    pub fn dismiss_hint(hint: Hint) -> ();
    pub fn forget_recent_vault(path: String) -> Settings;
    /// Asks where to create a vault; None if the user cancels.
    pub fn choose_new_vault(title: &str) -> Option<String>;
    /// Asks which vault to open; None if the user cancels.
    pub fn choose_vault(title: &str) -> Option<String>;
    pub fn create_vault(path: String) -> OpenVault;
    pub fn open_vault(path: String) -> OpenVault;
    pub fn close_vault() -> ();
    pub fn vault_status() -> Option<OpenVault>;

    // Accounts and profiles.
    pub fn account_offers() -> Vec<AccountOffer>;
    pub fn overview() -> VaultOverview;
    pub fn account_view(account_id: &str) -> AccountView;
    pub fn add_account(input: &NewAccountInput) -> String;
    pub fn delete_account(account_id: &str) -> ();
    pub fn set_account_owners(account_id: &str, profile_ids: &[String]) -> ();
    pub fn set_live_quotes(account_id: &str, enabled: bool) -> ();
    pub fn add_profile(name: &str, color: Option<&str>) -> String;
    pub fn update_profile(profile_id: &str, name: &str, color: Option<&str>) -> ();
    pub fn delete_profile(profile_id: &str) -> ();

    // Transactions.
    pub fn transactions(profile_id: Option<&str>) -> Vec<TransactionRow>;
    pub fn review_inbox(profile_id: Option<&str>) -> Vec<TransactionRow>;
    pub fn transaction_details(transaction_id: &str) -> TransactionDetails;
    pub fn propose_category(transaction_id: &str, category_id: &str) -> CorrectionOutcome;
    pub fn apply_to_one(transaction_id: &str, category_id: &str) -> ();
    pub fn apply_and_learn(
        transaction_id: &str,
        category_id: &str,
        keyword: Option<&str>,
    ) -> ();
    pub fn count_keyword_matches(
        transaction_id: &str,
        category_id: &str,
        keyword: &str,
    ) -> usize;
    pub fn dismiss_suggestion(transaction_id: &str) -> ();
    pub fn assign_category(transaction_ids: &[String], category_id: &str) -> BulkAssignment;
    pub fn undo_assignment(assignment: &BulkAssignment) -> ();
    /// The `columns` are the titles, see `Engine::export_transactions`.
    pub fn export_transactions(
        path: &str,
        transaction_ids: &[String],
        columns: &[String; EXPORT_COLUMNS],
    ) -> ();
    /// Applies the rules and the models to what is still open in one account. Long, see
    /// `Shell::progress`.
    pub fn classify_account(account_id: &str) -> ClassificationOutcome;

    // Imports. The long ones report their progress, see `Shell::progress`.
    pub fn review_import(account_id: &str, paths: &[String]) -> ImportReview;
    pub fn commit_import(review_id: u64) -> ImportOutcome;
    pub fn delete_import(batch_id: &str) -> ();

    // Depot.
    pub fn depot_snapshot(account_id: &str, date: CalendarDate) -> DepotSnapshot;
    pub fn refresh_quotes(account_id: &str) -> QuoteRefresh;

    // Dashboard and recurring series.
    pub fn dashboard(profile_id: Option<&str>, period: Option<Period>) -> DashboardView;
    pub fn spending_details(
        profile_id: Option<&str>,
        period: Period,
        category_ids: &[Option<String>],
    ) -> Vec<TransactionRow>;
    pub fn series_candidates(profile_id: Option<&str>) -> Vec<SeriesCandidate>;
    pub fn rename_series(merchant_key: &str, label: &str) -> ();
    pub fn set_series_hidden(merchant_key: &str, hidden: bool) -> ();
    pub fn reset_series(merchant_key: &str) -> ();
    pub fn add_manual_series(input: &ManualSeriesInput) -> String;
    pub fn update_manual_series(id: &str, input: &ManualSeriesInput) -> ();
    pub fn delete_manual_series(id: &str) -> ();

    // Categories.
    pub fn managed_categories() -> Vec<ManagedCategory>;
    pub fn add_category(input: &CategoryInput) -> String;
    pub fn update_category(category_id: &str, input: &CategoryInput) -> ();
    pub fn delete_category(category_id: &str) -> ();
    pub fn set_category_enabled(category_id: &str, enabled: bool) -> ();

    // Classification.
    pub fn rules_view() -> RulesView;
    pub fn rules_without_counts() -> RulesView;
    pub fn add_rule(rule: &RuleInput) -> ();
    pub fn update_rule(rule_id: &str, rule: &RuleInput) -> ();
    pub fn delete_rule(rule_id: &str) -> ();
    pub fn restore_rule(rule: &BuiltInRule) -> ();
    pub fn test_rule(text: &str) -> Option<WinningRule>;
    pub fn explain(request: &ExplainRequest) -> ExplanationView;
    pub fn rerun_counts() -> RerunCounts;
    pub fn rerun_classification(scope: RerunScope) -> RerunOutcome;
    pub fn classifier_settings() -> ClassifierSettings;
    pub fn save_classifier_settings(settings: ClassifierSettings) -> ();
    pub fn embedding_available() -> bool;

    // File dialogs.
    /// Asks which statements to import; None if the user cancels.
    pub fn choose_statements(title: &str) -> Option<Vec<String>>;
    /// Asks where to write a CSV export; None if the user cancels.
    pub fn choose_export_target(title: &str, file_name: &str) -> Option<String>;

    // About.
    /// Opens the project's page on GitHub in the browser.
    pub fn open_repository() -> ();
}
