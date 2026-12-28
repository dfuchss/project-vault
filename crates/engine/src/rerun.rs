use vault_protocol::{ClassificationOutcome, Progress, RerunCounts, RerunOutcome, RerunScope};
use vault_store::{CategorySource, Transaction, Vault};

use crate::{Engine, EngineResult, error::StepResult, lookup::account, rules_pass::commit_rules};

impl Engine {
    /// How many transactions a re-run would look at, by its scope.
    pub fn rerun_counts(&self) -> EngineResult<RerunCounts> {
        self.read(|vault| {
            let mut counts = RerunCounts {
                uncategorized: 0,
                all_except_manual: 0,
            };
            for account in vault.accounts()? {
                for transaction in vault.transactions(&account.id)? {
                    counts.uncategorized += usize::from(transaction.category_id.is_none());
                    counts.all_except_manual += usize::from(!is_manual(&transaction));
                }
            }
            Ok(counts)
        })
    }

    /// Classifies the transactions of every account again.
    pub fn rerun_classification(
        &self,
        scope: RerunScope,
        on_progress: &dyn Fn(Progress),
    ) -> EngineResult<RerunOutcome> {
        // One transaction: some dropped categories come from rules that no longer exist, so a
        // failure before the new ones are stored would lose them.
        let (account_ids, cleared, committed) = self.write(|vault| {
            let accounts = vault.accounts()?;
            let (mut cleared, mut committed) = (0, 0);
            for account in &accounts {
                if scope == RerunScope::AllExceptManual {
                    cleared += clear_automatic_categories(vault, &account.id)?;
                }
                committed += commit_rules(vault, account)?;
            }
            let ids: Vec<String> = accounts.into_iter().map(|account| account.id).collect();
            Ok((ids, cleared, committed))
        })?;
        let suggestions = self.suggest(&account_ids, on_progress)?;
        Ok(RerunOutcome {
            cleared,
            classification: ClassificationOutcome {
                committed,
                suggested: suggestions.suggested,
                embedding_failed: suggestions.embedding_failed,
            },
        })
    }
}

impl Engine {
    /// Categorizes what is still open in one account, like after an import.
    pub fn classify_account(
        &self,
        account_id: &str,
        on_progress: &dyn Fn(Progress),
    ) -> EngineResult<ClassificationOutcome> {
        let committed = self.write(|vault| commit_rules(vault, &account(vault, account_id)?))?;
        let suggestions = self.suggest(&[account_id.to_owned()], on_progress)?;
        Ok(ClassificationOutcome {
            committed,
            suggested: suggestions.suggested,
            embedding_failed: suggestions.embedding_failed,
        })
    }
}

fn clear_automatic_categories(vault: &Vault, account_id: &str) -> StepResult<usize> {
    let mut cleared = 0;
    for transaction in vault.transactions(account_id)? {
        if transaction.category_id.is_some() && !is_manual(&transaction) {
            vault.set_transaction_category(&transaction.id, None, None)?;
            vault.clear_suggestion(&transaction.id)?;
            cleared += 1;
        }
    }
    Ok(cleared)
}

pub(crate) fn is_manual(transaction: &Transaction) -> bool {
    transaction.category_source == Some(CategorySource::Manual)
}
