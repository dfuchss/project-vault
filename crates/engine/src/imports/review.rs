use std::path::Path;

use vault_import::{
    DedupKeys, DepotImport, ImportError, SourceDocument, StatementImport, coarse_key,
    duplicate_flags, import_depot, import_statement,
};
use vault_protocol::{
    AccountType, Bank, FilePreview, ImportFailure, ImportWarning, PreviewContent, PreviewPosition,
    PreviewTransaction, StatementCheck,
};
use vault_store::{Account, NewTransaction, Vault};

use super::{PendingContent, PendingFile};
use crate::{accounts::statement_kind, convert::calendar_date, error::StepResult};

/// A parsed file.
pub(super) enum Parsed {
    Statement(StatementImport),
    Depot(DepotImport),
}

/// Parses a file as a statement of the account's bank and type. Anything else is refused, so that
/// it cannot end up in the wrong account.
pub(super) fn parse(account: &Account, path: &Path) -> Result<Parsed, ImportError> {
    let document = SourceDocument::read(path)?;
    // An older account may name an unknown bank; then every bank is tried.
    let bank = Bank::from_institution(account.institution.as_deref());
    let banks = bank.map_or_else(|| Bank::ALL.to_vec(), |bank| vec![bank]);
    if account.account_type == AccountType::Depot {
        import_depot(&document, &banks).map(Parsed::Depot)
    } else {
        let accepted = [statement_kind(account.account_type)];
        import_statement(&document, &accepted, &banks).map(Parsed::Statement)
    }
}

pub(super) fn failure(error: ImportError) -> ImportFailure {
    let detail = error.to_string();
    match error {
        ImportError::Read(_) | ImportError::Pdf(_) => ImportFailure::Unreadable { detail },
        ImportError::PasswordProtected => ImportFailure::PasswordProtected,
        ImportError::Unsupported => ImportFailure::Unsupported,
        ImportError::WrongBank { found, expected } => ImportFailure::WrongBank { found, expected },
        ImportError::WrongKind { found, accepted } => ImportFailure::WrongKind { found, accepted },
        ImportError::MissingHeader | ImportError::InvalidAmount | ImportError::InvalidDate => {
            ImportFailure::Malformed { detail }
        }
    }
}

/// Compares a parsed file with what the account holds and with the files `before` it in the same
/// review: what to store later, and what to show.
pub(super) fn preview(
    vault: &Vault,
    account: &Account,
    before: &[PendingFile],
    source_name: String,
    parsed: Parsed,
) -> StepResult<(PendingFile, FilePreview)> {
    let (view, content) = match parsed {
        Parsed::Statement(import) => {
            preview_statement(vault, account, before, &source_name, import)?
        }
        Parsed::Depot(import) => preview_depot(vault, account, &source_name, import)?,
    };
    let file = PendingFile {
        source_name,
        content,
    };
    Ok((file, view))
}

/// The keys of all transactions the account will hold once the files `before` are stored.
fn known_keys(
    vault: &Vault,
    account: &Account,
    before: &[PendingFile],
) -> StepResult<Vec<DedupKeys>> {
    let stored = vault.transactions(&account.id)?;
    let stored = stored.into_iter().map(|transaction| DedupKeys {
        coarse_key: coarse_key(transaction.booking_date, transaction.amount_cents),
        content_hash: transaction.dedup_hash,
    });
    let pending = before.iter().flat_map(|file| match &file.content {
        PendingContent::Transactions { new, .. } => new.as_slice(),
        PendingContent::Depot(_) => &[],
    });
    let pending = pending.map(|transaction| DedupKeys {
        coarse_key: coarse_key(transaction.booking_date, transaction.amount_cents),
        content_hash: transaction.dedup_hash.clone(),
    });
    Ok(stored.chain(pending).collect())
}

fn preview_statement(
    vault: &Vault,
    account: &Account,
    before: &[PendingFile],
    source_name: &str,
    import: StatementImport,
) -> StepResult<(FilePreview, PendingContent)> {
    let statement = &import.statement;
    let keys = DedupKeys::of_statement(&statement.transactions);
    let (mut new, mut rows) = (Vec::new(), Vec::new());
    let flags = duplicate_flags(&known_keys(vault, account, before)?, &keys);
    for ((transaction, keys), is_duplicate) in statement.transactions.iter().zip(keys).zip(flags) {
        if !is_duplicate {
            new.push(NewTransaction {
                booking_date: transaction.booking_date,
                value_date: transaction.value_date,
                amount_cents: transaction.amount_cents,
                currency: statement.currency.to_owned(),
                counterparty: transaction.counterparty.clone(),
                purpose: transaction.purpose.clone(),
                booking_type: transaction.booking_type.clone(),
                dedup_hash: keys.content_hash,
            });
        }
        rows.push(PreviewTransaction {
            booking_date: calendar_date(transaction.booking_date),
            counterparty: transaction.counterparty.clone(),
            purpose: transaction.purpose.clone(),
            amount_cents: transaction.amount_cents,
            is_duplicate,
        });
    }
    let mut warnings = mismatch_warnings(account, statement.institution, statement.iban.as_deref());
    if !rows.is_empty() && new.is_empty() {
        warnings.push(ImportWarning::NothingNew {
            transactions: rows.len(),
        });
    }
    let view = FilePreview {
        source_name: source_name.to_owned(),
        check: check_of(import.balance.ok, import.balance.verifiable()),
        warnings,
        content: PreviewContent::Transactions {
            duplicates: rows.len() - new.len(),
            rows,
        },
    };
    Ok((view, PendingContent::Transactions { import, new }))
}

fn preview_depot(
    vault: &Vault,
    account: &Account,
    source_name: &str,
    import: DepotImport,
) -> StepResult<(FilePreview, PendingContent)> {
    let statement = &import.statement;
    let mut warnings = mismatch_warnings(account, statement.institution, None);
    if let Some(date) = statement.valuation_date
        && vault.valuation_dates(&account.id)?.contains(&date)
    {
        warnings.push(ImportWarning::ReplacesSnapshot {
            date: calendar_date(date),
        });
    }
    let positions = statement
        .positions
        .iter()
        .map(|position| PreviewPosition {
            name: position.name.clone(),
            market_value_cents: position.market_value_cents,
        })
        .collect();
    let view = FilePreview {
        source_name: source_name.to_owned(),
        check: check_of(import.check.ok, import.check.total_value_cents.is_some()),
        warnings,
        content: PreviewContent::Depot {
            valuation_date: statement.valuation_date.map(calendar_date),
            positions,
        },
    };
    Ok((view, PendingContent::Depot(import)))
}

const fn check_of(passed: bool, is_verifiable: bool) -> StatementCheck {
    match (passed, is_verifiable) {
        (true, _) => StatementCheck::Passed,
        (false, true) => StatementCheck::Failed,
        (false, false) => StatementCheck::NotVerifiable,
    }
}

/// Warns if the IBAN or the bank of the account is known and differs from the statement.
fn mismatch_warnings(
    account: &Account,
    statement_bank: &str,
    statement_iban: Option<&str>,
) -> Vec<ImportWarning> {
    let mut warnings = Vec::new();
    if let (Some(own), Some(stated)) = (account.iban.as_deref(), statement_iban) {
        let (own_plain, stated_plain) = (plain_iban(own), plain_iban(stated));
        let both_known = !own_plain.is_empty() && !stated_plain.is_empty();
        if both_known && own_plain != stated_plain {
            warnings.push(ImportWarning::IbanMismatch {
                account: own.to_owned(),
                statement: stated.to_owned(),
            });
        }
    }
    let own = account.institution.as_deref().unwrap_or_default().trim();
    let both_known = !own.is_empty() && !statement_bank.trim().is_empty();
    if both_known && !is_same_bank(own, statement_bank) {
        warnings.push(ImportWarning::BankMismatch {
            account: own.to_owned(),
            statement: statement_bank.to_owned(),
        });
    }
    warnings
}

fn plain_iban(iban: &str) -> String {
    let characters = iban.chars().filter(|character| character.is_alphanumeric());
    characters.flat_map(char::to_uppercase).collect()
}

fn is_same_bank(a: &str, b: &str) -> bool {
    let (a, b) = (a.to_uppercase(), b.to_uppercase());
    a.contains(&b) || b.contains(&a)
}

#[cfg(test)]
mod tests {
    use super::*;

    const IBAN: &str = "DE02120300000000202051";

    fn warnings(
        bank: Option<&str>,
        iban: Option<&str>,
        statement_iban: &str,
    ) -> Vec<ImportWarning> {
        let account = Account {
            id: String::new(),
            name: String::new(),
            account_type: AccountType::Giro,
            currency: "EUR".to_owned(),
            institution: bank.map(str::to_owned),
            iban: iban.map(str::to_owned),
            opening_balance_cents: 0,
            opening_date: None,
            created_at: 0,
            live_quotes: false,
        };
        mismatch_warnings(&account, "DKB", Some(statement_iban))
    }

    #[test]
    fn a_matching_or_unknown_account_raises_no_warning() {
        let spaced = "de02 1203 0000 0000 2020 51";
        for (bank, iban) in [
            (Some("DKB"), Some(spaced)),
            (Some("DKB Bank"), None),
            (Some("dkb"), Some("")),
            (Some(" "), None),
            (None, None),
        ] {
            assert_eq!(warnings(bank, iban, IBAN), [], "{bank:?} {iban:?}");
        }
        assert_eq!(warnings(None, Some(IBAN), ""), []);
    }

    #[test]
    fn another_iban_and_another_bank_each_raise_a_warning() {
        let other = "DE89370400440532013000";
        assert_eq!(
            warnings(Some("ING"), Some(other), IBAN),
            [
                ImportWarning::IbanMismatch {
                    account: other.to_owned(),
                    statement: IBAN.to_owned(),
                },
                ImportWarning::BankMismatch {
                    account: "ING".to_owned(),
                    statement: "DKB".to_owned(),
                },
            ]
        );
    }
}
