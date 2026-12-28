//! The events the backend sends to the UI, by name, with their payloads.

use serde::{Deserialize, Serialize};

/// How far a long command is; the payload is a [`Progress`](crate::Progress). Sent while
/// `review_import`, `commit_import` and `rerun_classification` run.
pub const PROGRESS_EVENT: &str = "progress";

/// Sent when the embedding model has been loaded after opening a vault; the payload is an
/// [`EmbedderStatus`].
pub const EMBEDDER_EVENT: &str = "embedder-status";

/// Sent when the user chose "About Project Vault" in the macOS menu bar; without a payload.
pub const ABOUT_EVENT: &str = "show-about";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmbedderStatus {
    /// Whether the model for suggestions by meaning works.
    pub available: bool,
}
