use std::{path::PathBuf, sync::Arc};

use jiff::civil::{Date, date};
use tempfile::TempDir;
use vault_classification::{Embedder, EmbedderError, NoopEmbedder};
use vault_engine::Engine;
use vault_protocol::{AccountType, ClassificationOutcome, RerunScope};
use vault_store::{NewAccount, NewTransaction, Transaction, Vault};

pub(crate) const TODAY: Date = date(2026, 8, 9);

/// An engine on a new vault. [`vault`](Self::vault) opens the same file beside it, to prepare and
/// to check what no command does.
pub(crate) struct TestEngine {
    folder: TempDir,
    pub(crate) engine: Engine,
}

impl TestEngine {
    pub(crate) fn new() -> Self {
        Self::with_embedder(NoopEmbedder)
    }

    pub(crate) fn with_embedder(embedder: impl Embedder + 'static) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("v.pvault");
        let engine = Engine::create(&path, Arc::new(embedder)).unwrap();
        Self {
            folder,
            engine: engine.with_today(TODAY),
        }
    }

    /// Closes the vault and opens it again, with a change in between.
    pub(crate) fn reopen_after(self, change: impl FnOnce(&Vault)) -> Self {
        self.engine.close().unwrap();
        let path = self.folder.path().join("v.pvault");
        change(&Vault::open(&path).unwrap());
        let engine = Engine::open(&path, Arc::new(NoopEmbedder)).unwrap();
        Self {
            folder: self.folder,
            engine: engine.with_today(TODAY),
        }
    }

    pub(crate) fn file(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    pub(crate) fn vault(&self) -> Vault {
        Vault::open(self.engine.path()).unwrap()
    }

    pub(crate) fn add_account(&self, account_type: AccountType) -> String {
        let account = NewAccount::new(account_type.name(), account_type);
        self.vault().add_account(&account).unwrap()
    }

    pub(crate) fn add(&self, account: &str, transactions: &[NewTransaction]) {
        let added = self
            .vault()
            .insert_transactions(account, None, transactions)
            .unwrap();
        assert_eq!(added, transactions.len());
    }

    /// A Giro account with card payments to these counterparties.
    pub(crate) fn giro_with(&self, counterparties: &[&str]) -> String {
        let account = self.add_account(AccountType::Giro);
        let payments: Vec<_> = counterparties.iter().map(|name| payment(name)).collect();
        self.add(&account, &payments);
        account
    }

    /// Classifies like after an import.
    pub(crate) fn classify(&self) -> ClassificationOutcome {
        let outcome = self
            .engine
            .rerun_classification(RerunScope::Uncategorized, &|_| ())
            .unwrap();
        assert_eq!(outcome.cleared, 0);
        outcome.classification
    }

    /// The only transaction whose counterparty and purpose contain `text`.
    pub(crate) fn find(&self, text: &str) -> Transaction {
        let vault = self.vault();
        let mut found: Vec<Transaction> = vault
            .accounts()
            .unwrap()
            .iter()
            .flat_map(|account| vault.transactions(&account.id).unwrap())
            .filter(|row| {
                let counterparty = row.counterparty.as_deref().unwrap_or_default();
                format!("{counterparty} {}", row.purpose).contains(text)
            })
            .collect();
        assert_eq!(found.len(), 1, "transactions with {text}");
        found.remove(0)
    }

    pub(crate) fn category_of(&self, text: &str) -> Option<String> {
        self.find(text).category_id
    }

    pub(crate) fn suggestion_for(&self, text: &str) -> Option<String> {
        self.find(text).suggested_category_id
    }
}

/// A card payment of 11.60 euros.
pub(crate) fn payment(counterparty: &str) -> NewTransaction {
    booking(Some(counterparty), "purpose", -1160)
}

pub(crate) fn booking(
    counterparty: Option<&str>,
    purpose: &str,
    amount_cents: i64,
) -> NewTransaction {
    NewTransaction {
        booking_date: date(2026, 7, 1),
        value_date: None,
        amount_cents,
        currency: "EUR".to_owned(),
        counterparty: counterparty.map(str::to_owned),
        purpose: purpose.to_owned(),
        booking_type: Some("Umsatz".to_owned()),
        dedup_hash: format!("{counterparty:?} {purpose} {amount_cents}"),
    }
}

/// An embedder whose vector for a text is that of the first word it contains, ignoring case, and
/// that points elsewhere for any other text.
pub(crate) struct WordEmbedder(pub(crate) &'static [(&'static str, [f32; 3])]);

impl Embedder for WordEmbedder {
    fn available(&self) -> bool {
        true
    }

    fn embed(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>, EmbedderError> {
        let vector = |text: &&str| {
            let text = text.to_uppercase();
            let known = self.0.iter().find(|(word, _)| text.contains(word));
            known.map_or(vec![0.0, 0.0, 1.0], |(_, vector)| vector.to_vec())
        };
        Ok(texts.iter().map(vector).collect())
    }
}

pub(crate) const RESTAURANTS: WordEmbedder = WordEmbedder(&[
    ("RESTAURANT", [1.0, 0.0, 0.0]),
    ("TRATTORIA", [1.0, 0.0, 0.0]),
]);
