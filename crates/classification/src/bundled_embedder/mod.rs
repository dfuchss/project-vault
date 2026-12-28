//! The embedder with the model that is compiled into the program (feature `bundled-model`).

#[cfg_attr(not(embedding_model), path = "no_engine.rs")]
mod engine;

use std::sync::{Mutex, OnceLock, PoisonError};

use crate::embedder::{Embedder, EmbedderError};
use engine::Engine;

/// The model expects a task prefix. One prefix for all texts keeps their similarities comparable.
const PREFIX: &str = "query: ";

/// Loaded once per process, on first use: loading takes a moment and ONNX Runtime allows only one
/// environment.
static ENGINE: OnceLock<Result<Mutex<Engine>, EmbedderError>> = OnceLock::new();

/// Runs multilingual-e5-small on the CPU. All instances share one loaded model.
///
/// The model is third-party work under the MIT License, so its notice must ship with the program.
#[derive(Debug, Clone, Copy, Default)]
pub struct BundledEmbedder;

fn loaded_engine() -> Result<&'static Mutex<Engine>, EmbedderError> {
    ENGINE
        .get_or_init(|| Engine::load().map(Mutex::new))
        .as_ref()
        .map_err(Clone::clone)
}

impl Embedder for BundledEmbedder {
    fn available(&self) -> bool {
        loaded_engine().is_ok()
    }

    fn embed(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>, EmbedderError> {
        let mut engine = loaded_engine()?
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        texts
            .iter()
            .map(|text| engine.embed(&format!("{PREFIX}{text}")))
            .collect()
    }
}
