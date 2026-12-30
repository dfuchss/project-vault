use jiff::civil::Date;
use vault_protocol::CategoryKind;

use crate::merchant::is_blank;

/// What the analysis needs to know about a transaction (signed cents).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transaction {
    pub account_id: String,
    pub amount_cents: i64,
    pub date: Date,
    pub category_id: Option<String>,
    pub kind: Option<CategoryKind>,
    pub counterparty: Option<String>,
}

impl Transaction {
    /// Transfers are movements between the user's own accounts and count nowhere.
    pub(crate) fn is_transfer(&self) -> bool {
        self.kind == Some(CategoryKind::Transfer)
    }

    pub(crate) fn is_spending(&self) -> bool {
        !self.is_transfer() && self.amount_cents < 0
    }

    /// The counterparty, unless it is blank.
    pub(crate) fn named_counterparty(&self) -> Option<&str> {
        self.counterparty.as_deref().filter(|name| !is_blank(name))
    }
}
