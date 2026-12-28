use jiff::civil::Date;
use rust_decimal::Decimal;

/// One security of a Depot statement: a position at a point in time, not a transaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DepotPosition {
    pub name: String,
    pub isin: Option<String>,
    pub wkn: Option<String>,
    /// Keeps the decimal places of the statement (`2.50000`).
    pub quantity: Decimal,
    /// The price as printed; it may have more than two decimals (`109,2466 EUR`).
    pub price_text: Option<String>,
    pub market_value_cents: i64,
    pub currency: String,
}

/// The holdings snapshot of one securities account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedDepotStatement {
    pub template_id: &'static str,
    pub institution: &'static str,
    pub depot_number: Option<String>,
    pub valuation_date: Option<Date>,
    pub currency: &'static str,
    pub positions: Vec<DepotPosition>,
    pub total_value_cents: Option<i64>,
    pub stated_position_count: Option<usize>,
}

/// The integrity check of a Depot statement: the market values must add up to the stated total
/// and the number of positions must match the stated one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DepotCheck {
    pub sum_of_positions_cents: i64,
    pub total_value_cents: Option<i64>,
    pub difference_cents: Option<i64>,
    pub position_count_ok: bool,
    pub ok: bool,
}

impl DepotCheck {
    pub fn of(statement: &ParsedDepotStatement) -> Self {
        let sum = statement
            .positions
            .iter()
            .map(|position| position.market_value_cents)
            .sum();
        let difference = statement.total_value_cents.map(|total| sum - total);
        let position_count_ok = statement
            .stated_position_count
            .is_none_or(|count| count == statement.positions.len());
        Self {
            sum_of_positions_cents: sum,
            total_value_cents: statement.total_value_cents,
            difference_cents: difference,
            position_count_ok,
            ok: difference == Some(0) && position_count_ok,
        }
    }
}

/// A Depot statement with the outcome of its check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DepotImport {
    pub statement: ParsedDepotStatement,
    pub check: DepotCheck,
}

impl From<ParsedDepotStatement> for DepotImport {
    fn from(statement: ParsedDepotStatement) -> Self {
        let check = DepotCheck::of(&statement);
        Self { statement, check }
    }
}
