use jiff::civil::Date;

/// What kind of statement a template produces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum StatementKind {
    Giro,
    CreditCard,
    Depot,
}

impl StatementKind {
    pub const ALL: &'static [Self] = &[Self::Giro, Self::CreditCard, Self::Depot];
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedTransaction {
    pub booking_date: Date,
    pub value_date: Option<Date>,
    /// Signed: negative is money out.
    pub amount_cents: i64,
    pub counterparty: Option<String>,
    pub purpose: String,
    pub raw_text: String,
    pub booking_type: Option<String>,
}

/// One parsed statement file, before it is committed to a vault.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedStatement {
    pub template_id: &'static str,
    pub kind: StatementKind,
    pub institution: &'static str,
    pub account_ref: Option<String>,
    pub iban: Option<String>,
    pub statement_number: Option<String>,
    pub period_start: Option<Date>,
    pub period_end: Option<Date>,
    pub currency: &'static str,
    pub opening_balance_cents: Option<i64>,
    pub closing_balance_cents: Option<i64>,
    pub transactions: Vec<ParsedTransaction>,
}

/// The integrity check of a statement: opening balance plus all transactions must equal the
/// closing balance. If not, something was misparsed and the import needs a manual review.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BalanceCheck {
    pub opening_cents: Option<i64>,
    pub closing_cents: Option<i64>,
    pub sum_cents: i64,
    pub computed_closing_cents: Option<i64>,
    pub difference_cents: Option<i64>,
    pub ok: bool,
}

impl BalanceCheck {
    pub fn of(statement: &ParsedStatement) -> Self {
        let sum_cents = statement.transactions.iter().map(|t| t.amount_cents).sum();
        let computed = statement
            .opening_balance_cents
            .map(|opening| opening + sum_cents);
        let difference = computed
            .zip(statement.closing_balance_cents)
            .map(|(computed, closing)| computed - closing);
        Self {
            opening_cents: statement.opening_balance_cents,
            closing_cents: statement.closing_balance_cents,
            sum_cents,
            computed_closing_cents: computed,
            difference_cents: difference,
            ok: difference == Some(0),
        }
    }

    /// Whether the check could run at all. CSV exports have no opening balance, which is "not
    /// verifiable" and must not be shown as a mismatch.
    pub fn verifiable(&self) -> bool {
        self.opening_cents.is_some() && self.closing_cents.is_some()
    }
}

/// A statement with the outcome of its check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatementImport {
    pub statement: ParsedStatement,
    pub balance: BalanceCheck,
}

impl From<ParsedStatement> for StatementImport {
    fn from(statement: ParsedStatement) -> Self {
        let balance = BalanceCheck::of(&statement);
        Self { statement, balance }
    }
}
