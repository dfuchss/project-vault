//! The commands on the open vault. Each forwards to the method of the engine with its name.
//!
//! All run off the main thread. Those that can take long run on a thread for blocking work, so
//! that they hold up nothing else.

pub(crate) mod accounts;
pub(crate) mod categories;
pub(crate) mod classification;
pub(crate) mod dashboard;
pub(crate) mod depot;
pub(crate) mod files;
pub(crate) mod imports;
pub(crate) mod transactions;

use crate::error::CommandResult;
use crate::state::AppState;
use tauri::{AppHandle, Emitter};
use vault_engine::Engine;
use vault_protocol::{CommandError, PROGRESS_EVENT, Progress};

/// Runs slow `work` with the open vault on a thread for blocking work.
async fn in_background<T: Send + 'static>(
    state: &AppState,
    work: impl FnOnce(&Engine) -> CommandResult<T> + Send + 'static,
) -> CommandResult<T> {
    let engine = state.engine()?;
    tauri::async_runtime::spawn_blocking(move || work(&engine))
        .await
        .map_err(|error| CommandError::VaultUnusable {
            detail: error.to_string(),
        })?
}

/// Reports progress to the window.
fn report_to(app: AppHandle) -> impl Fn(Progress) {
    move |progress| {
        // Progress that cannot be shown is no reason to stop the work.
        let _ = app.emit_to(crate::window::MAIN_WINDOW, PROGRESS_EVENT, progress);
    }
}
