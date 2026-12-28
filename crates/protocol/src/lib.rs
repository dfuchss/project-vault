//! Types shared by the backend crates and the UI (serde only, builds to wasm): the domain enums,
//! the views the UI shows, and the logic it runs itself.

mod accounts;
mod calendar;
mod categories;
mod classification;
mod dashboard;
mod depot;
mod domain;
mod error;
mod events;
mod explanation;
mod imports;
mod shell;
mod transactions;
mod typed_input;

pub use accounts::{
    AccountOffer, AccountSummary, AccountView, ImportBatchView, NewAccountInput, ProfileView,
    VaultOverview,
};
pub use calendar::{CalendarDate, CalendarMonth, InvalidDate};
pub use categories::{
    CategoryInput, CategoryView, MIN_KEYWORD_LENGTH, ManagedCategory, assignable_categories,
    is_mixed_sign, is_valid_keyword, parse_keywords,
};
pub use classification::{
    BuiltInRule, ClassifierSettings, RerunCounts, RerunOutcome, RerunScope, RuleInput, RuleView,
    RulesView, USER_RULE_PRIORITY, WinningRule,
};
pub use dashboard::{
    AmountChange, BalancePoint, BalanceProjection, CashFlow, DashboardView, ForecastView,
    ManualSeriesInput, MonthTotals, Period, PeriodTotals, SeriesCandidate, SeriesOrigin,
    SeriesView, SpendingSlice, VariableSpending,
};
pub use depot::{DepotSnapshot, DepotView, HoldingView, QuoteRefresh, SnapshotEntry};
pub use domain::{
    AccountType, Bank, Cadence, CategoryKind, CategorySource, RuleSource, StatementKind,
    allowed_kinds_for_amount, category_allowed_for_amount,
};
pub use error::{CommandError, InputField, Item};
pub use events::{EMBEDDER_EVENT, EmbedderStatus, PROGRESS_EVENT};
pub use explanation::{
    AccountDefault, DecisionOutcome, EmbeddingDetails, EmbeddingStep, ExplainRequest,
    ExplanationView, MatchingRule, MergeStep, MergeVerdict, ModelState, Proposal, RuleVerdict,
    SimilarCategory, StatisticalDetails, StatisticalScore, StatisticalStep, WordEvidence,
};
pub use imports::{
    ClassificationOutcome, FileFailure, FilePreview, ImportFailure, ImportOutcome, ImportReview,
    ImportWarning, PreviewContent, PreviewPosition, PreviewTransaction, Progress, ProgressStage,
    StatementCheck,
};
pub use shell::{Hint, Language, OpenVault, RecentVault, Settings, Theme};
pub use transactions::{
    BulkAssignment, CategoryFilter, CorrectionOutcome, EXPORT_COLUMNS, ListFilter,
    PreviousCategory, Selection, SortOrder, TransactionDetails, TransactionRow, has_reviewable,
    initial_review_filter, months_of, pending_count,
};
pub use typed_input::{parse_amount, parse_date};
