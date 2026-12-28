//! Turning text into vectors.

/// Why there is no vector.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EmbedderError {
    #[error("this build contains no embedding model")]
    NotBundled,
    #[error("the embedding model cannot be loaded: {0}")]
    Load(String),
    #[error("the embedding model failed: {0}")]
    Inference(String),
}

/// Turns text into dense vectors for semantic similarity. An embedder may be unavailable; callers
/// then go without the embedding suggestions.
pub trait Embedder: Send + Sync {
    /// Whether [`embed`](Self::embed) can work. The first call may load the model, which is slow.
    fn available(&self) -> bool;

    /// One vector per text, in the same order.
    fn embed(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>, EmbedderError>;
}

/// An embedder without a model.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoopEmbedder;

impl Embedder for NoopEmbedder {
    fn available(&self) -> bool {
        false
    }

    fn embed(&self, _texts: &[&str]) -> Result<Vec<Vec<f32>>, EmbedderError> {
        Err(EmbedderError::NotBundled)
    }
}
