//! Suggesting categories for what the rules leave open. The models are slow, so they run between
//! reading their inputs and storing the suggestions, without the vault.

use vault_classification::{EmbeddingClassifier, StatisticalClassifier};
use vault_protocol::{ClassifierSettings, Progress, ProgressStage};
use vault_store::Vault;

use crate::{
    Engine, EngineResult,
    catalog::{Catalog, text_of},
    error::StepResult,
    models::{TrainingData, embedding_proposal, merge, single, statistical_proposal},
    settings::read_settings,
    vectors::Vectors,
};

/// What came of a suggestion pass.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct SuggestionOutcome {
    pub(crate) suggested: usize,
    pub(crate) embedding_failed: bool,
}

/// A transaction that needs a suggestion.
struct OpenTransaction {
    id: String,
    text: String,
    amount_cents: i64,
}

/// An account with open transactions. Its models learn from its own transactions only.
struct AccountInput {
    open: Vec<OpenTransaction>,
    training: TrainingData,
}

struct Inputs {
    catalog: Catalog,
    settings: ClassifierSettings,
    accounts: Vec<AccountInput>,
}

struct Suggestion {
    transaction_id: String,
    category_id: String,
}

impl Engine {
    /// Suggests a category for every transaction of the accounts that has neither a category nor a
    /// suggestion.
    pub(crate) fn suggest(
        &self,
        account_ids: &[String],
        on_progress: &dyn Fn(Progress),
    ) -> EngineResult<SuggestionOutcome> {
        let inputs = self.read(|vault| read_inputs(vault, account_ids))?;
        if inputs.accounts.is_empty() {
            return Ok(SuggestionOutcome::default());
        }
        let wants_embedding = inputs.settings.embedding_enabled && self.vectors.available();
        let has_vectors = wants_embedding && learn_vectors(&self.vectors, &inputs, on_progress);

        let mut suggestions = Vec::new();
        for account in &inputs.accounts {
            let vectors = has_vectors.then_some(&self.vectors);
            suggestions.extend(suggestions_for(account, &inputs, vectors));
        }
        Ok(SuggestionOutcome {
            suggested: self.write(|vault| store(vault, &suggestions))?,
            embedding_failed: wants_embedding && !has_vectors,
        })
    }
}

fn read_inputs(vault: &Vault, account_ids: &[String]) -> StepResult<Inputs> {
    let settings = read_settings(vault)?;
    let catalog = Catalog::read(vault)?;
    let mut accounts = Vec::new();
    if settings.statistical_enabled || settings.embedding_enabled {
        for account_id in account_ids {
            let transactions = vault.transactions(account_id)?;
            let open: Vec<OpenTransaction> = transactions
                .iter()
                .filter(|row| row.category_id.is_none() && row.suggested_category_id.is_none())
                .map(|row| OpenTransaction {
                    id: row.id.clone(),
                    text: text_of(row),
                    amount_cents: row.amount_cents,
                })
                .collect();
            if !open.is_empty() {
                let training = TrainingData::new(&catalog, &transactions);
                accounts.push(AccountInput { open, training });
            }
        }
    }
    Ok(Inputs {
        catalog,
        settings,
        accounts,
    })
}

/// Embeds every text the pass needs. Returns whether that worked.
fn learn_vectors(vectors: &Vectors, inputs: &Inputs, on_progress: &dyn Fn(Progress)) -> bool {
    let training: Vec<_> = inputs
        .accounts
        .iter()
        .flat_map(|account| account.training.embedded_texts())
        .collect();
    let open = inputs.accounts.iter().flat_map(|account| &account.open);
    let texts: Vec<&str> = training
        .iter()
        .map(|example| example.text.as_str())
        .chain(open.map(|transaction| transaction.text.as_str()))
        .collect();
    let report = |done, total| {
        on_progress(Progress {
            stage: ProgressStage::Suggesting,
            done,
            total,
        });
    };
    vectors.learn(&texts, &report).is_ok()
}

fn suggestions_for(
    account: &AccountInput,
    inputs: &Inputs,
    vectors: Option<&Vectors>,
) -> Vec<Suggestion> {
    let settings = &inputs.settings;
    let statistical: Option<StatisticalClassifier> = settings
        .statistical_enabled
        .then(|| account.training.statistical(settings.statistical_threshold));
    let margin = single(settings.embedding_margin);
    let embedding: Option<(EmbeddingClassifier, &Vectors)> = vectors.and_then(|vectors| {
        let classifier = account.training.embedding(vectors, margin).ok()?;
        Some((classifier, vectors))
    });
    account
        .open
        .iter()
        .filter_map(|transaction| {
            let accepts = |id: &str| inputs.catalog.fits_amount(id, transaction.amount_cents);
            let by_words = statistical
                .as_ref()
                .and_then(|model| model.classify(&transaction.text, accepts))
                .map(|suggestion| statistical_proposal(suggestion, settings));
            let by_meaning = embedding
                .as_ref()
                .and_then(|(model, vectors)| {
                    model.classify(&vectors.of(&transaction.text).ok()?, accepts)
                })
                .map(|suggestion| embedding_proposal(suggestion, settings));
            Some(Suggestion {
                transaction_id: transaction.id.clone(),
                category_id: merge(by_words, by_meaning).category_id?,
            })
        })
        .collect()
}

/// Stores the suggestions that are still wanted: the user may have gone on working meanwhile.
fn store(vault: &Vault, suggestions: &[Suggestion]) -> StepResult<usize> {
    let catalog = Catalog::read(vault)?;
    let mut stored = 0;
    for suggestion in suggestions {
        let is_open = vault
            .transaction(&suggestion.transaction_id)?
            .is_some_and(|row| row.category_id.is_none() && row.suggested_category_id.is_none());
        if is_open && catalog.is_enabled(&suggestion.category_id) {
            vault.set_suggested_category(&suggestion.transaction_id, &suggestion.category_id)?;
            stored += 1;
        }
    }
    Ok(stored)
}
