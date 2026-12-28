use vault_import::{DepotImport, StatementImport};
use vault_store::{BatchKind, NewHolding, NewImportBatch, NewTransaction, Vault};

use super::{PendingContent, PendingFile};
use crate::error::StepResult;

/// Stores a reviewed file with its origin, and returns how many entries that were.
pub(super) fn store_file(vault: &Vault, account_id: &str, file: &PendingFile) -> StepResult<usize> {
    let source_name = file.source_name.clone();
    match &file.content {
        PendingContent::Transactions { import, new } => {
            let batch = transaction_batch(source_name, import, new);
            let batch_id = vault.create_batch(account_id, &batch)?;
            let inserted = vault.insert_transactions(account_id, Some(&batch_id), new)?;
            if inserted == 0 {
                vault.delete_batch(&batch_id)?;
            }
            Ok(inserted)
        }
        PendingContent::Depot(import) => {
            let batch_id = vault.create_batch(account_id, &depot_batch(source_name, import))?;
            let holdings = holdings_of(import);
            let date = import.statement.valuation_date;
            vault.store_depot_snapshot(account_id, date, Some(&batch_id), &holdings)?;
            Ok(holdings.len())
        }
    }
}

fn transaction_batch(
    source_name: String,
    import: &StatementImport,
    new: &[NewTransaction],
) -> NewImportBatch {
    let statement = &import.statement;
    NewImportBatch {
        kind: BatchKind::Transactions,
        source_name,
        institution: Some(statement.institution.to_owned()),
        statement_number: statement.statement_number.clone(),
        period_start: statement.period_start,
        period_end: statement.period_end,
        valuation_date: None,
        end_balance_cents: statement.closing_balance_cents,
        reconciled: import.balance.ok,
        item_count: item_count(new.len()),
    }
}

fn depot_batch(source_name: String, import: &DepotImport) -> NewImportBatch {
    let statement = &import.statement;
    NewImportBatch {
        kind: BatchKind::Depot,
        source_name,
        institution: Some(statement.institution.to_owned()),
        statement_number: None,
        period_start: None,
        period_end: None,
        valuation_date: statement.valuation_date,
        end_balance_cents: statement.total_value_cents,
        reconciled: import.check.ok,
        item_count: item_count(statement.positions.len()),
    }
}

fn holdings_of(import: &DepotImport) -> Vec<NewHolding> {
    let positions = import.statement.positions.iter();
    positions
        .map(|position| NewHolding {
            isin: position.isin.clone(),
            wkn: position.wkn.clone(),
            name: position.name.clone(),
            quantity: position.quantity.to_string(),
            price_text: position.price_text.clone(),
            market_value_cents: position.market_value_cents,
            currency: position.currency.clone(),
            quote_at: None,
        })
        .collect()
}

fn item_count(items: usize) -> u32 {
    u32::try_from(items).unwrap_or(u32::MAX)
}
