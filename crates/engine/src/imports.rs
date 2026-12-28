//! Importing statements in two steps: files are parsed and reviewed first, then stored.

mod review;
mod store;

use std::path::PathBuf;

use vault_import::{DepotImport, StatementImport};
use vault_protocol::{
    ClassificationOutcome, CommandError, FileFailure, ImportOutcome, ImportReview, Progress,
    ProgressStage,
};
use vault_store::NewTransaction;

use crate::{
    Engine, EngineResult,
    engine::{file_name, lock},
    lookup::account,
    rules_pass::commit_rules,
};
use review::{failure, preview};
use store::store_file;

/// Parsed files that wait for the user's review.
pub(crate) struct PendingImport {
    review_id: u64,
    account_id: String,
    files: Vec<PendingFile>,
}

struct PendingFile {
    source_name: String,
    content: PendingContent,
}

enum PendingContent {
    Transactions {
        import: StatementImport,
        /// The transactions that neither the vault nor an earlier file of the review holds.
        new: Vec<NewTransaction>,
    },
    Depot(DepotImport),
}

impl Engine {
    /// Parses files for an account and says what importing them would do. Stores nothing. A new
    /// review replaces the one before.
    pub fn review_import(
        &self,
        account_id: &str,
        paths: &[PathBuf],
        on_progress: &dyn Fn(Progress),
    ) -> EngineResult<ImportReview> {
        let account = self.read(|vault| account(vault, account_id))?;
        let (mut files, mut previews, mut failures) = (Vec::new(), Vec::new(), Vec::new());
        for (done, path) in paths.iter().enumerate() {
            on_progress(Progress {
                stage: ProgressStage::ReadingFiles,
                done,
                total: paths.len(),
            });
            let source_name = file_name(path);
            match review::parse(&account, path) {
                Ok(parsed) => {
                    let (file, view) =
                        self.read(|vault| preview(vault, &account, &files, source_name, parsed))?;
                    files.push(file);
                    previews.push(view);
                }
                Err(error) => failures.push(FileFailure {
                    source_name,
                    reason: failure(error),
                }),
            }
        }
        let mut pending = lock(&self.pending_import);
        let id = pending
            .as_ref()
            .map_or(1, |previous| previous.review_id + 1);
        *pending = Some(PendingImport {
            review_id: id,
            account_id: account.id,
            files,
        });
        Ok(ImportReview {
            id,
            files: previews,
            failures,
        })
    }

    /// Stores the files of a review, all or none, and categorizes the new transactions.
    pub fn commit_import(
        &self,
        review_id: u64,
        on_progress: &dyn Fn(Progress),
    ) -> EngineResult<ImportOutcome> {
        let pending = lock(&self.pending_import)
            .take_if(|pending| pending.review_id == review_id)
            .ok_or(CommandError::NoPendingImport)?;
        let (stored, committed) = self.write(|vault| {
            let account = account(vault, &pending.account_id)?;
            let mut stored = 0;
            for file in &pending.files {
                stored += store_file(vault, &account.id, file)?;
            }
            Ok((stored, commit_rules(vault, &account)?))
        })?;
        let suggestions = self.suggest(&[pending.account_id], on_progress)?;
        Ok(ImportOutcome {
            stored,
            classification: ClassificationOutcome {
                committed,
                suggested: suggestions.suggested,
                embedding_failed: suggestions.embedding_failed,
            },
        })
    }
}
