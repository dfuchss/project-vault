use vault_protocol::{BulkAssignment, PreviousCategory};
use vault_store::Vault;

use crate::{
    Engine, EngineResult,
    corrections::set_manually,
    error::StepResult,
    lookup::{assignable_category, transaction},
};

impl Engine {
    /// Gives one category to many transactions. This teaches no rule: an arbitrary selection has
    /// no common merchant.
    pub fn assign_category(
        &self,
        transaction_ids: &[String],
        category_id: &str,
    ) -> EngineResult<BulkAssignment> {
        self.write(|vault| {
            let transactions = transaction_ids
                .iter()
                .map(|id| transaction(vault, id))
                .collect::<StepResult<Vec<_>>>()?;
            let amounts: Vec<i64> = transactions.iter().map(|row| row.amount_cents).collect();
            assignable_category(vault, category_id, &amounts)?;
            for transaction in &transactions {
                set_manually(vault, &transaction.id, category_id)?;
            }
            let previous = transactions
                .into_iter()
                .map(|transaction| PreviousCategory {
                    transaction_id: transaction.id,
                    category_id: transaction.category_id,
                    category_source: transaction.category_source,
                    suggested_category_id: transaction.suggested_category_id,
                })
                .collect();
            Ok(BulkAssignment {
                category_id: category_id.to_owned(),
                previous,
            })
        })
    }

    /// Puts every transaction back as it was, with its suggestion. A category that was deleted
    /// since then stays away.
    pub fn undo_assignment(&self, assignment: &BulkAssignment) -> EngineResult<()> {
        self.write(|vault| {
            let categories = vault.categories()?;
            let existing = |id: &Option<String>| {
                id.clone()
                    .filter(|id| categories.iter().any(|category| category.id == *id))
            };
            for previous in &assignment.previous {
                let category_id = existing(&previous.category_id);
                let suggestion = existing(&previous.suggested_category_id);
                restore(
                    vault,
                    previous,
                    category_id.as_deref(),
                    suggestion.as_deref(),
                )?;
            }
            Ok(())
        })
    }
}

fn restore(
    vault: &Vault,
    previous: &PreviousCategory,
    category_id: Option<&str>,
    suggestion: Option<&str>,
) -> StepResult<()> {
    let id = &previous.transaction_id;
    let source = category_id.and(previous.category_source);
    vault.set_transaction_category(id, category_id, source)?;
    match suggestion {
        Some(suggestion) => vault.set_suggested_category(id, suggestion)?,
        None => vault.clear_suggestion(id)?,
    }
    Ok(())
}
