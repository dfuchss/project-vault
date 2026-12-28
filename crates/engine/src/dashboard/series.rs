//! Changing the list of recurring series.

use vault_analytics::manual_series_candidates;
use vault_protocol::{ManualSeriesInput, SeriesCandidate};
use vault_store::{NewManualRecurring, Vault};

use super::history::History;
use crate::{
    Engine, EngineResult,
    convert::{calendar_date, civil_date},
    error::StepResult,
    lookup::name,
};

impl Engine {
    /// The counterparties to choose from for an own series, biggest amount first.
    pub fn series_candidates(
        &self,
        profile_id: Option<&str>,
    ) -> EngineResult<Vec<SeriesCandidate>> {
        let history = self.read(|vault| History::read(vault, profile_id))?;
        let detected = history.detected(self.today());
        let candidates = manual_series_candidates(&history.transactions, &detected);
        Ok(candidates
            .into_iter()
            .map(|candidate| SeriesCandidate {
                label: candidate.label,
                amount_cents: candidate.amount_cents,
                last_date: calendar_date(candidate.last_date),
                category_id: candidate.category_id,
                transactions: candidate.transactions,
            })
            .collect())
    }

    /// Renames a detected series and shows it if it was hidden. A blank name brings the detected
    /// one back.
    pub fn rename_series(&self, merchant_key: &str, label: &str) -> EngineResult<()> {
        let label = Some(label.trim()).filter(|label| !label.is_empty());
        self.write(|vault| Ok(vault.set_recurring_override(merchant_key, label, false)?))
    }

    /// Hides a detected series, or shows it again. It keeps the name the user gave it.
    pub fn set_series_hidden(&self, merchant_key: &str, hidden: bool) -> EngineResult<()> {
        self.write(|vault| {
            let label = own_label(vault, merchant_key)?;
            Ok(vault.set_recurring_override(merchant_key, label.as_deref(), hidden)?)
        })
    }

    /// Takes back every change to a detected series.
    pub fn reset_series(&self, merchant_key: &str) -> EngineResult<()> {
        self.write(|vault| Ok(vault.clear_recurring_override(merchant_key)?))
    }

    /// Adds a series of the user and returns its id.
    pub fn add_manual_series(&self, input: &ManualSeriesInput) -> EngineResult<String> {
        self.write(|vault| Ok(vault.add_manual_recurring(&stored_series(input)?)?))
    }

    pub fn update_manual_series(&self, id: &str, input: &ManualSeriesInput) -> EngineResult<()> {
        self.write(|vault| Ok(vault.update_manual_recurring(id, &stored_series(input)?)?))
    }

    pub fn delete_manual_series(&self, id: &str) -> EngineResult<()> {
        self.write(|vault| Ok(vault.delete_manual_recurring(id)?))
    }
}

fn own_label(vault: &Vault, merchant_key: &str) -> StepResult<Option<String>> {
    let mut overrides = vault.recurring_overrides()?;
    Ok(overrides
        .remove(merchant_key)
        .and_then(|change| change.label))
}

fn stored_series(input: &ManualSeriesInput) -> EngineResult<NewManualRecurring<'_>> {
    Ok(NewManualRecurring {
        label: name(&input.label)?,
        category_id: input.category_id.as_deref(),
        cadence: input.cadence,
        amount_cents: input.amount_cents,
        next_date: civil_date(input.next_date),
    })
}
