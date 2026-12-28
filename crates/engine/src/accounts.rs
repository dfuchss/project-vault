//! Accounts, their owners and their import history.

use vault_import::is_supported;
use vault_protocol::{
    AccountOffer, AccountSummary, AccountType, AccountView, Bank, CommandError, NewAccountInput,
    StatementKind, VaultOverview,
};
use vault_store::{Account, NewAccount, Vault};

use crate::{
    Engine, EngineResult,
    convert::{batch_view, category_view, count, profile_view, transaction_row},
    depot::depot_view,
    error::StepResult,
    lookup::{account, name},
};

/// The kind of statement an account of this type is fed with.
pub(crate) const fn statement_kind(account_type: AccountType) -> StatementKind {
    match account_type {
        AccountType::Giro | AccountType::Tagesgeld => StatementKind::Giro,
        AccountType::Kreditkarte => StatementKind::CreditCard,
        AccountType::Depot => StatementKind::Depot,
    }
}

/// The accounts that can be added, by bank: those whose statements can be imported.
pub fn account_offers() -> Vec<AccountOffer> {
    let supported = |bank: Bank| -> Vec<AccountType> {
        let types = AccountType::ALL.iter().copied();
        types
            .filter(|&account_type| is_supported(bank, statement_kind(account_type)))
            .collect()
    };
    vault_import::supported_banks()
        .into_iter()
        .map(|bank| AccountOffer {
            bank,
            account_types: supported(bank),
        })
        .collect()
}

impl Engine {
    /// The profiles, accounts and categories. Fetch it again after every change.
    pub fn overview(&self) -> EngineResult<VaultOverview> {
        self.read(|vault| {
            let accounts = vault.accounts()?;
            Ok(VaultOverview {
                profiles: vault.profiles()?.into_iter().map(profile_view).collect(),
                accounts: accounts
                    .into_iter()
                    .map(|account| account_summary(vault, account))
                    .collect::<StepResult<_>>()?,
                categories: vault.categories()?.into_iter().map(category_view).collect(),
            })
        })
    }

    /// Everything on the screen of one account.
    pub fn account_view(&self, account_id: &str) -> EngineResult<AccountView> {
        self.read(|vault| {
            let account = account(vault, account_id)?;
            let is_depot = account.account_type == AccountType::Depot;
            Ok(AccountView {
                transactions: vault
                    .transactions(account_id)?
                    .into_iter()
                    .map(transaction_row)
                    .collect(),
                imports: vault
                    .batches(account_id)?
                    .into_iter()
                    .map(batch_view)
                    .collect(),
                depot: is_depot
                    .then(|| depot_view(vault, account_id))
                    .transpose()?,
                account: account_summary(vault, account)?,
            })
        })
    }

    /// Adds an account and returns its id.
    pub fn add_account(&self, input: &NewAccountInput) -> EngineResult<String> {
        let NewAccountInput {
            bank, account_type, ..
        } = *input;
        if !is_supported(bank, statement_kind(account_type)) {
            return Err(CommandError::AccountNotSupported { bank, account_type });
        }
        let iban = Some(input.iban.trim()).filter(|iban| !iban.is_empty());
        let owners: Vec<&str> = input.owner_ids.iter().map(String::as_str).collect();
        self.write(|vault| {
            Ok(vault.add_account(&NewAccount {
                institution: Some(bank.name()),
                iban,
                owner_profile_ids: &owners,
                ..NewAccount::new(name(&input.name)?, account_type)
            })?)
        })
    }

    /// Deletes an account with all its transactions and holdings.
    pub fn delete_account(&self, account_id: &str) -> EngineResult<()> {
        self.write(|vault| Ok(vault.delete_account(account_id)?))
    }

    /// Replaces the owners of an account.
    pub fn set_account_owners(&self, account_id: &str, profile_ids: &[String]) -> EngineResult<()> {
        let owners: Vec<&str> = profile_ids.iter().map(String::as_str).collect();
        self.write(|vault| Ok(vault.set_account_owners(account_id, &owners)?))
    }

    /// Allows or forbids fetching live prices for a Depot. Ask the user before allowing it.
    pub fn set_live_quotes(&self, account_id: &str, enabled: bool) -> EngineResult<()> {
        self.write(|vault| Ok(vault.set_live_quotes_enabled(account_id, enabled)?))
    }

    /// Reverts an import: deletes its transactions or holdings.
    pub fn delete_import(&self, batch_id: &str) -> EngineResult<()> {
        self.write(|vault| Ok(vault.delete_batch(batch_id)?))
    }

    /// Adds a profile and returns its id. The colour is `#RRGGBB`.
    pub fn add_profile(&self, profile_name: &str, color: Option<&str>) -> EngineResult<String> {
        self.write(|vault| Ok(vault.add_profile(name(profile_name)?, color)?))
    }

    pub fn update_profile(
        &self,
        profile_id: &str,
        profile_name: &str,
        color: Option<&str>,
    ) -> EngineResult<()> {
        self.write(|vault| Ok(vault.update_profile(profile_id, name(profile_name)?, color)?))
    }

    /// Deletes a profile. Its accounts stay, without this owner.
    pub fn delete_profile(&self, profile_id: &str) -> EngineResult<()> {
        self.write(|vault| Ok(vault.delete_profile(profile_id)?))
    }
}

fn account_summary(vault: &Vault, account: Account) -> StepResult<AccountSummary> {
    let owners = vault.profiles_for_account(&account.id)?;
    let kind = statement_kind(account.account_type);
    let bank = Bank::from_institution(account.institution.as_deref());
    Ok(AccountSummary {
        balance_cents: vault.current_balance_cents(&account.id)?,
        owner_ids: owners.into_iter().map(|profile| profile.id).collect(),
        uncategorized_count: count(vault.uncategorized_count(&account.id)?),
        // An older account may name an unknown bank; then every template is tried.
        can_import: bank.is_none_or(|bank| is_supported(bank, kind)),
        id: account.id,
        name: account.name,
        account_type: account.account_type,
        institution: account.institution,
        iban: account.iban,
        live_quotes: account.live_quotes,
    })
}
