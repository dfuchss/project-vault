//! Stands in for the engine in builds without the model.

use crate::embedder::EmbedderError;

/// Cannot exist, because loading always fails.
pub(super) enum Engine {}

impl Engine {
    pub(super) fn load() -> Result<Self, EmbedderError> {
        Err(EmbedderError::NotBundled)
    }

    pub(super) fn embed(&mut self, _text: &str) -> Result<Vec<f32>, EmbedderError> {
        match *self {}
    }
}
