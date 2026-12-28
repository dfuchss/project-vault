//! The sidebar, the header of an account and its import history.

use serde::{Deserialize, Serialize};

use crate::{
    AccountType, Bank, CalendarDate, CategoryView, DepotView, StatementCheck, TransactionRow,
};

/// Everything the frame around the screens shows, and what every screen looks up by id.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VaultOverview {
    /// By name.
    pub profiles: Vec<ProfileView>,
    /// By name.
    pub accounts: Vec<AccountSummary>,
    /// Every category by name, the disabled ones included.
    pub categories: Vec<CategoryView>,
}

impl VaultOverview {
    /// The accounts of a profile; without one, all.
    pub fn accounts_of(&self, profile_id: Option<&str>) -> impl Iterator<Item = &AccountSummary> {
        self.accounts.iter().filter(move |account| {
            profile_id.is_none_or(|profile| account.owner_ids.iter().any(|owner| owner == profile))
        })
    }

    /// How many transactions of a profile's accounts wait for a category: the badge of the
    /// review inbox.
    pub fn review_count(&self, profile_id: Option<&str>) -> usize {
        self.accounts_of(profile_id)
            .map(|account| account.uncategorized_count)
            .sum()
    }

    pub fn category(&self, id: &str) -> Option<&CategoryView> {
        self.categories.iter().find(|category| category.id == id)
    }

    pub fn account(&self, id: &str) -> Option<&AccountSummary> {
        self.accounts.iter().find(|account| account.id == id)
    }
}

/// A person of the household.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileView {
    pub id: String,
    pub name: String,
    /// `#RRGGBB`.
    pub color: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountSummary {
    pub id: String,
    pub name: String,
    pub account_type: AccountType,
    /// The name of a [`Bank`], or free text in older vaults.
    pub institution: Option<String>,
    pub iban: Option<String>,
    /// The closing balance or Depot value of the newest import, if there is one.
    pub balance_cents: Option<i64>,
    /// The profiles that own it, by name; several for a joint account.
    pub owner_ids: Vec<String>,
    /// Includes the transactions that have a suggestion.
    pub uncategorized_count: usize,
    /// Whether the user allowed fetching live prices.
    pub live_quotes: bool,
    /// Whether any statement can be imported into it.
    pub can_import: bool,
}

/// An account to add.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewAccountInput {
    pub name: String,
    pub bank: Bank,
    pub account_type: AccountType,
    /// May be blank.
    pub iban: String,
    pub owner_ids: Vec<String>,
}

/// The account types whose statements of a bank can be imported.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountOffer {
    pub bank: Bank,
    pub account_types: Vec<AccountType>,
}

/// The screen of one account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountView {
    pub account: AccountSummary,
    /// Newest first. Empty for a Depot.
    pub transactions: Vec<TransactionRow>,
    /// Newest first.
    pub imports: Vec<ImportBatchView>,
    /// Only for a Depot.
    pub depot: Option<DepotView>,
}

/// One import: an entry of the history, and the origin of a transaction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportBatchView {
    pub id: String,
    /// The name of the imported file, or of the source of live prices.
    pub source_name: String,
    pub statement_number: Option<String>,
    pub period_start: Option<CalendarDate>,
    pub period_end: Option<CalendarDate>,
    /// The day of a Depot snapshot.
    pub valuation_date: Option<CalendarDate>,
    /// Milliseconds since 1970.
    pub imported_at: i64,
    pub item_count: u32,
    /// The balance check; `None` for live prices, which have no totals to check against.
    pub check: Option<StatementCheck>,
}
