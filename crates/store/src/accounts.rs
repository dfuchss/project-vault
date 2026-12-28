use jiff::civil::Date;
use rusqlite::Row;
use vault_protocol::AccountType;

use crate::{
    StoreError, Vault,
    column::{read_name, read_optional_date},
    vault::{new_id, now},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub id: String,
    pub name: String,
    pub account_type: AccountType,
    pub currency: String,
    pub institution: Option<String>,
    pub iban: Option<String>,
    pub opening_balance_cents: i64,
    pub opening_date: Option<Date>,
    pub created_at: i64,
    /// Whether the user allowed fetching live prices for this account.
    pub live_quotes: bool,
}

impl Account {
    fn read(row: &Row<'_>) -> Result<Self, StoreError> {
        Ok(Self {
            id: row.get("id")?,
            name: row.get("name")?,
            account_type: read_name(row, "type", AccountType::from_name)?,
            currency: row.get("currency")?,
            institution: row.get("institution")?,
            iban: row.get("iban")?,
            opening_balance_cents: row.get("openingBalanceCents")?,
            opening_date: read_optional_date(row, "openingDate")?,
            created_at: row.get("createdAt")?,
            live_quotes: row.get("liveQuotes")?,
        })
    }
}

/// An account to add.
#[derive(Debug, Clone, Copy)]
pub struct NewAccount<'a> {
    pub name: &'a str,
    pub account_type: AccountType,
    pub institution: Option<&'a str>,
    pub iban: Option<&'a str>,
    pub currency: &'a str,
    pub owner_profile_ids: &'a [&'a str],
}

impl<'a> NewAccount<'a> {
    /// A euro account without institution, IBAN and owners.
    pub const fn new(name: &'a str, account_type: AccountType) -> Self {
        Self {
            name,
            account_type,
            institution: None,
            iban: None,
            currency: "EUR",
            owner_profile_ids: &[],
        }
    }
}

impl Vault {
    /// Every account, by name.
    pub fn accounts(&self) -> Result<Vec<Account>, StoreError> {
        self.query(
            "SELECT * FROM account ORDER BY name, rowid",
            [],
            Account::read,
        )
    }

    pub fn account(&self, id: &str) -> Result<Option<Account>, StoreError> {
        self.query_optional("SELECT * FROM account WHERE id = ?", [id], Account::read)
    }

    /// The accounts a profile owns alone or jointly, by name.
    pub fn accounts_for_profile(&self, profile_id: &str) -> Result<Vec<Account>, StoreError> {
        self.query(
            "SELECT account.* FROM account
             JOIN accountOwner ON account.id = accountOwner.accountId
             WHERE accountOwner.profileId = ?
             ORDER BY account.name, account.rowid",
            [profile_id],
            Account::read,
        )
    }

    /// Adds an account with its owners and returns its id.
    pub fn add_account(&self, account: &NewAccount<'_>) -> Result<String, StoreError> {
        let id = new_id();
        self.in_transaction(|| {
            self.execute(
                "INSERT INTO account(id, name, type, currency, institution, iban, openingBalanceCents, openingDate, createdAt)
                 VALUES (?, ?, ?, ?, ?, ?, 0, NULL, ?)",
                (
                    &id,
                    account.name,
                    account.account_type.name(),
                    account.currency,
                    account.institution,
                    account.iban,
                    now(),
                ),
            )?;
            self.set_account_owners(&id, account.owner_profile_ids)
        })?;
        Ok(id)
    }

    /// Deletes an account with its transactions, holdings, import batches and owners.
    pub fn delete_account(&self, id: &str) -> Result<(), StoreError> {
        self.in_transaction(|| {
            self.execute("DELETE FROM txn WHERE accountId = ?", [id])?;
            self.execute("DELETE FROM holding WHERE accountId = ?", [id])?;
            self.execute("DELETE FROM importBatch WHERE accountId = ?", [id])?;
            self.execute("DELETE FROM accountOwner WHERE accountId = ?", [id])?;
            self.execute("DELETE FROM account WHERE id = ?", [id])?;
            Ok(())
        })
    }

    /// Switches live prices on or off for one account. They are off by default.
    pub fn set_live_quotes_enabled(
        &self,
        account_id: &str,
        enabled: bool,
    ) -> Result<(), StoreError> {
        self.execute(
            "UPDATE account SET liveQuotes = ? WHERE id = ?",
            (enabled, account_id),
        )?;
        Ok(())
    }

    /// The closing balance or Depot value of the newest import, if there is one.
    pub fn current_balance_cents(&self, account_id: &str) -> Result<Option<i64>, StoreError> {
        let latest = self.query_optional(
            "SELECT endBalanceCents FROM importBatch
             WHERE accountId = ? ORDER BY importedAt DESC, rowid DESC LIMIT 1",
            [account_id],
            |row| Ok(row.get(0)?),
        )?;
        Ok(latest.flatten())
    }

    /// The sum of all transactions of an account.
    pub fn net_flow_cents(&self, account_id: &str) -> Result<i64, StoreError> {
        self.query_number(
            "SELECT COALESCE(SUM(amountCents), 0) FROM txn WHERE accountId = ?",
            account_id,
        )
    }
}
