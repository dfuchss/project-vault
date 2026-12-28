//! Importing statements: choose the files, review what they hold, store them.

use super::import_review::ReviewContent;
use crate::api;
use crate::components::dialog::Modal;
use crate::i18n::{Language, dialogs, main_screen, use_language};
use crate::state::Shell;
use crate::vault_data::VaultData;
use leptos::prelude::*;
use leptos::task::spawn_local;
use vault_protocol::{FilePreview, ImportOutcome, ImportReview, PreviewContent, ProgressStage};

/// What the dialog shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Step {
    Reading { files: usize },
    Reviewing(ImportReview),
    Storing { items: usize },
}

/// The import into one account.
#[derive(Clone, Copy)]
pub(super) struct StatementImport {
    account_id: StoredValue<String>,
    /// None while the dialog is closed. Closing it drops a review, but not what is being stored.
    step: RwSignal<Option<Step>>,
    /// Whether files are being chosen, read or stored.
    pub busy: RwSignal<bool>,
    data: VaultData,
    shell: Shell,
    language: Signal<Language>,
}

impl StatementImport {
    pub(super) fn new(account_id: StoredValue<String>) -> Self {
        Self {
            account_id,
            step: RwSignal::new(None),
            busy: RwSignal::new(false),
            data: expect_context(),
            shell: expect_context(),
            language: use_language(),
        }
    }

    /// Asks for the files and reviews them.
    pub(super) fn choose(self) {
        if self.busy.get_untracked() {
            return;
        }
        self.busy.set(true);
        spawn_local(async move {
            let title = main_screen::import_statements_dialog_title(self.language.get_untracked());
            let chosen = self.shell.report(api::choose_statements(title).await);
            if let Some(paths) = chosen.flatten().filter(|paths| !paths.is_empty()) {
                self.read(paths).await;
            }
            self.busy.set(false);
        });
    }

    /// Reviews files dropped on the window, unless a dialog is open.
    pub(super) fn review_dropped(self, paths: Vec<String>) {
        if paths.is_empty() || self.busy.get_untracked() || is_dialog_open() {
            return;
        }
        self.busy.set(true);
        spawn_local(async move {
            self.read(paths).await;
            self.busy.set(false);
        });
    }

    async fn read(self, paths: Vec<String>) {
        let Some(account_id) = self.account_id.try_get_value() else {
            return;
        };
        self.step.set(Some(Step::Reading { files: paths.len() }));
        self.shell.progress.set(None);
        let result = api::review_import(&account_id, &paths).await;
        self.shell.progress.set(None);
        let review = self.shell.report(result);
        // Closed meanwhile, the review is not wanted any more.
        self.step.update(|step| {
            if step.is_some() {
                *step = review.map(Step::Reviewing);
            }
        });
    }

    /// Stores what the review shows.
    fn commit(self) {
        let reviewed = self.step.with_untracked(|step| match step {
            Some(Step::Reviewing(review)) => Some((
                review.id,
                item_count(review),
                source_label(self.language.get_untracked(), &review.files),
            )),
            _ => None,
        });
        let Some((review_id, items, source)) = reviewed else {
            return;
        };
        self.busy.set(true);
        self.step.set(Some(Step::Storing { items }));
        spawn_local(async move {
            self.shell.progress.set(None);
            let result = api::commit_import(review_id).await;
            self.shell.progress.set(None);
            self.step.set(None);
            self.busy.set(false);
            if let Some(outcome) = self.shell.report(result) {
                self.announce(outcome, &source);
            }
            // Also after an error: it may have come after the rows were stored.
            self.data.changed();
        });
    }

    fn announce(self, outcome: ImportOutcome, source: &str) {
        let settings = self.shell.settings;
        let language = settings.with_untracked(|settings| settings.language);
        let ImportOutcome {
            stored,
            classification,
        } = outcome;
        self.shell.toasts.success(main_screen::import_result(
            language,
            stored,
            source,
            classification.committed,
            classification.suggested,
        ));
        if classification.embedding_failed {
            let text = main_screen::suggestions_without_embedding(language);
            self.shell.toasts.error(text);
        }
    }
}

fn is_dialog_open() -> bool {
    let open = document().query_selector("dialog[open]");
    open.is_ok_and(|dialog| dialog.is_some())
}

/// How many transactions or positions importing the files would add.
pub(super) fn item_count(review: &ImportReview) -> usize {
    let files = review.files.iter();
    files
        .map(|file| match &file.content {
            PreviewContent::Transactions { rows, duplicates } => rows.len() - duplicates,
            PreviewContent::Depot { positions, .. } => positions.len(),
        })
        .sum()
}

/// The name of the file, or how many there are.
fn source_label(language: Language, files: &[FilePreview]) -> String {
    match files {
        [file] => file.source_name.clone(),
        files => dialogs::files_label(language, files.len()),
    }
}

/// The dialog that goes through the steps of an import.
#[component]
pub(super) fn ImportDialog(import: StatementImport) -> impl IntoView {
    let step = import.step;
    let language = use_language();
    let title = move || {
        step.with(|step| match step {
            None => String::new(),
            Some(Step::Reading { files }) => {
                main_screen::reading_statements(language.get(), *files)
            }
            Some(Step::Storing { items }) => main_screen::importing_items(language.get(), *items),
            Some(Step::Reviewing(review)) if review.files.len() > 1 => {
                dialogs::review_import_multi_title(language.get(), review.files.len())
            }
            Some(Step::Reviewing(_)) => dialogs::review_import_title(language.get()).to_owned(),
        })
    };
    let close = Callback::new(move |()| step.set(None));
    let content = move || match step.get() {
        None => ().into_any(),
        Some(Step::Reviewing(review)) => {
            view! { <ReviewContent review on_close=close on_confirm=move |()| import.commit() /> }
                .into_any()
        }
        Some(Step::Reading { .. } | Step::Storing { .. }) => {
            view! { <ImportProgress /> }.into_any()
        }
    };
    view! {
        <Modal
            open=Signal::derive(move || step.with(Option::is_some))
            on_close=move || step.set(None)
            title
            wide=true
        >
            {content}
        </Modal>
    }
}

/// How far the running command is; without a number until it reports one.
#[component]
fn ImportProgress() -> impl IntoView {
    let shell = expect_context::<Shell>();
    let language = use_language();
    let text = move || {
        let progress = shell.progress.get()?;
        let count = main_screen::progress_of(language.get(), progress.done, progress.total);
        Some(match progress.stage {
            ProgressStage::ReadingFiles => count,
            ProgressStage::Suggesting => {
                format!("{} {count}", main_screen::categorizing(language.get()))
            }
        })
    };
    let share = move || {
        let progress = shell.progress.get().filter(|progress| progress.total > 0)?;
        Some((progress.done * 100 / progress.total).to_string())
    };
    view! {
        <div class="import-progress">
            <progress
                max="100"
                value=share
                aria-label=move || main_screen::progress(language.get())
            />
            <p class="secondary tabular">{text}</p>
        </div>
    }
}
