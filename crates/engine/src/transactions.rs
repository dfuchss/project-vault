use std::cmp::Reverse;

use vault_protocol::{TransactionDetails, TransactionRow};
use vault_store::Vault;

use crate::{
    Engine, EngineResult,
    catalog::Catalog,
    convert::{batch_view, transaction_row},
    error::StepResult,
    lookup::{accounts_of, transaction},
};

impl Engine {
    /// The transactions of all accounts of a profile, newest first; without a profile, of all.
    pub fn transactions(&self, profile_id: Option<&str>) -> EngineResult<Vec<TransactionRow>> {
        self.read(|vault| transactions_of(vault, profile_id))
    }

    /// The review inbox: the transactions without a category, newest first.
    pub fn review_inbox(&self, profile_id: Option<&str>) -> EngineResult<Vec<TransactionRow>> {
        let mut rows = self.transactions(profile_id)?;
        rows.retain(|row| row.category_id.is_none());
        Ok(rows)
    }

    /// What the inspector shows of one transaction.
    pub fn transaction_details(&self, transaction_id: &str) -> EngineResult<TransactionDetails> {
        self.read(|vault| {
            let transaction = transaction(vault, transaction_id)?;
            let catalog = Catalog::read(vault)?;
            let suggestion = transaction.suggested_category_id.clone();
            let acceptable_suggestion = suggestion.filter(|id| {
                transaction.category_id.is_none()
                    && catalog.is_enabled(id)
                    && catalog.fits_amount(id, transaction.amount_cents)
            });
            let origin = match &transaction.import_batch_id {
                Some(batch_id) => vault.batch(batch_id)?.map(batch_view),
                None => None,
            };
            Ok(TransactionDetails {
                category_source: transaction.category_source,
                acceptable_suggestion,
                origin,
                transaction: transaction_row(transaction),
            })
        })
    }
}

fn transactions_of(vault: &Vault, profile_id: Option<&str>) -> StepResult<Vec<TransactionRow>> {
    let mut rows = Vec::new();
    for account in accounts_of(vault, profile_id)? {
        let transactions = vault.transactions(&account.id)?;
        rows.extend(transactions.into_iter().map(transaction_row));
    }
    rows.sort_by_key(|row| Reverse(row.booking_date));
    Ok(rows)
}
