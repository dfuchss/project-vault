//! The settings of the models. They are kept in the vault, as text.

use std::str::FromStr;

use vault_protocol::ClassifierSettings;
use vault_store::Vault;

use crate::{Engine, EngineResult, error::StepResult};

const STATISTICAL_ENABLED: &str = "classification.statistical.enabled";
const STATISTICAL_THRESHOLD: &str = "classification.statistical.threshold";
const EMBEDDING_ENABLED: &str = "classification.embedding.enabled";
/// Older vaults also have `classification.embedding.threshold`. It meant something else, so it must
/// not be read.
const EMBEDDING_MARGIN: &str = "classification.embedding.margin";

/// Reads the settings; what is missing or unreadable has its default.
pub(crate) fn read_settings(vault: &Vault) -> StepResult<ClassifierSettings> {
    let stored = vault.settings()?;
    let default = ClassifierSettings::default();
    let text = |key: &str| stored.get(key).map(String::as_str);
    Ok(ClassifierSettings {
        statistical_enabled: parsed(text(STATISTICAL_ENABLED), default.statistical_enabled),
        statistical_threshold: parsed(text(STATISTICAL_THRESHOLD), default.statistical_threshold),
        embedding_enabled: parsed(text(EMBEDDING_ENABLED), default.embedding_enabled),
        embedding_margin: parsed(text(EMBEDDING_MARGIN), default.embedding_margin),
    })
}

fn parsed<T: FromStr>(text: Option<&str>, default: T) -> T {
    text.and_then(|text| text.trim().parse().ok())
        .unwrap_or(default)
}

impl Engine {
    pub fn classifier_settings(&self) -> EngineResult<ClassifierSettings> {
        self.read(read_settings)
    }

    /// Applies from the next import or re-run on; existing suggestions stay.
    pub fn save_classifier_settings(&self, settings: ClassifierSettings) -> EngineResult<()> {
        self.write(|vault| {
            // `{:?}` writes 1.0 as "1.0", as app versions up to 0.5 store it.
            let threshold = format!("{:?}", settings.statistical_threshold);
            let margin = format!("{:?}", settings.embedding_margin);
            vault.set_setting(
                STATISTICAL_ENABLED,
                &settings.statistical_enabled.to_string(),
            )?;
            vault.set_setting(STATISTICAL_THRESHOLD, &threshold)?;
            vault.set_setting(EMBEDDING_ENABLED, &settings.embedding_enabled.to_string())?;
            vault.set_setting(EMBEDDING_MARGIN, &margin)?;
            Ok(())
        })
    }

    /// Whether this build has a working embedding model. The first call loads it, which takes
    /// seconds: call it from a background thread after opening a vault to warm it up.
    pub fn embedding_available(&self) -> bool {
        self.vectors.available()
    }
}
