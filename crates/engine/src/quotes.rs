//! Repricing a Depot with live quotes. The positions and quantities come from the newest imported
//! statement and are never changed; the result is one more snapshot, dated today.

use jiff::civil::Date;
use vault_protocol::QuoteRefresh;
use vault_quotes::{QuoteProvider, repriced_cents};
use vault_store::{BatchKind, Holding, NewHolding, NewImportBatch, Vault};

use crate::{Engine, EngineResult, error::StepResult};

/// Recorded as the source of a live snapshot.
const SOURCE_NAME: &str = "Börse Frankfurt";

/// What a refresh starts from. If it differs when the prices are there, they are out of date.
#[derive(Debug, PartialEq, Eq)]
enum Start {
    Blocked(QuoteRefresh),
    Statement(Vec<Holding>),
}

impl Engine {
    /// Fetches the current prices and stores them as today's snapshot. Only when the user asks for
    /// it, and only for an account that allows it.
    pub async fn refresh_quotes<P: QuoteProvider + Sync>(
        &self,
        provider: &P,
        account_id: &str,
    ) -> EngineResult<QuoteRefresh> {
        let today = self.today();
        if !provider.available() {
            return Ok(QuoteRefresh::Unavailable);
        }
        let start = self.read(|vault| start(vault, account_id, today))?;
        let statement = match &start {
            Start::Blocked(outcome) => return Ok(*outcome),
            Start::Statement(holdings) => holdings,
        };
        let mut holdings = Vec::with_capacity(statement.len());
        for holding in statement {
            holdings.push(reprice(provider, holding).await);
        }
        let repriced = holdings.iter().filter(|h| h.quote_at.is_some()).count();
        if repriced == 0 {
            return Ok(QuoteRefresh::NoQuotes);
        }
        self.write(|vault| match self::start(vault, account_id, today)? {
            Start::Blocked(outcome) => Ok(outcome),
            now if now != start => Ok(QuoteRefresh::Superseded),
            Start::Statement(_) => {
                let total_cents = store(vault, account_id, today, &holdings)?;
                Ok(QuoteRefresh::Refreshed {
                    repriced,
                    carried: holdings.len() - repriced,
                    total_cents,
                })
            }
        })
    }
}

fn start(vault: &Vault, account_id: &str, today: Date) -> StepResult<Start> {
    let is_allowed = vault
        .account(account_id)?
        .is_some_and(|account| account.live_quotes);
    if !is_allowed {
        return Ok(Start::Blocked(QuoteRefresh::Unavailable));
    }
    let statement_dates = vault.statement_valuation_dates(account_id)?;
    let Some(&newest) = statement_dates.first() else {
        return Ok(Start::Blocked(QuoteRefresh::NoStatement));
    };
    // Storing a snapshot replaces the one of the same day, and imported data must not be lost.
    if statement_dates.contains(&today) {
        return Ok(Start::Blocked(QuoteRefresh::StatementToday));
    }
    let holdings = vault.holdings_for_valuation_date(account_id, newest)?;
    Ok(if holdings.is_empty() {
        Start::Blocked(QuoteRefresh::NoStatement)
    } else {
        Start::Statement(holdings)
    })
}

/// The position at its current price, or with its statement value if it cannot be priced safely,
/// so that the total stays complete.
async fn reprice<P: QuoteProvider + Sync>(provider: &P, holding: &Holding) -> NewHolding {
    let mut position = NewHolding {
        isin: holding.isin.clone(),
        wkn: holding.wkn.clone(),
        name: holding.name.clone(),
        quantity: holding.quantity.clone(),
        price_text: holding.price_text.clone(),
        market_value_cents: holding.market_value_cents,
        currency: holding.currency.clone(),
        quote_at: None,
    };
    // A quote names no currency, so a price for a position in another one would be a guess.
    let isin = holding
        .isin
        .as_deref()
        .filter(|isin| !isin.trim().is_empty());
    let Some(isin) = isin.filter(|_| holding.currency.eq_ignore_ascii_case("EUR")) else {
        return position;
    };
    // Bonds are quoted in percent of their nominal value.
    let quote = provider.quote(isin).await.filter(|quote| quote.per_share);
    let value =
        quote.and_then(|quote| Some((repriced_cents(&holding.quantity, quote.price)?, quote)));
    if let Some((market_value_cents, quote)) = value {
        position.market_value_cents = market_value_cents;
        position.price_text = Some(quote.price.to_string());
        position.quote_at = Some(quote.as_of);
    }
    position
}

/// Stores the snapshot in place of an earlier one of today, and returns its total value.
fn store(vault: &Vault, account_id: &str, today: Date, holdings: &[NewHolding]) -> StepResult<i64> {
    for batch in vault.batches(account_id)? {
        if batch.kind == Some(BatchKind::Live) && batch.valuation_date == Some(today) {
            vault.delete_batch(&batch.id)?;
        }
    }
    let total_cents = holdings.iter().map(|h| h.market_value_cents).sum();
    let repriced = holdings.iter().filter(|h| h.quote_at.is_some()).count();
    let batch_id = vault.create_batch(
        account_id,
        &NewImportBatch {
            kind: BatchKind::Live,
            source_name: SOURCE_NAME.to_owned(),
            institution: Some(SOURCE_NAME.to_owned()),
            statement_number: None,
            period_start: None,
            period_end: None,
            valuation_date: Some(today),
            end_balance_cents: Some(total_cents),
            // There is no stated total to check against.
            reconciled: false,
            item_count: u32::try_from(repriced).unwrap_or(u32::MAX),
        },
    )?;
    vault.store_depot_snapshot(account_id, Some(today), Some(&batch_id), holdings)?;
    Ok(total_cents)
}
