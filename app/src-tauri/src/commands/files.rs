//! The file dialogs of the screens. They only return paths. The UI tests answer them
//! themselves (`src/ui_bridge.rs` refuses them).

use crate::vault::local_path;
use std::path::PathBuf;
use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt;

/// Asks which statements to import; None if the user cancels.
#[tauri::command(async)]
pub(crate) fn choose_statements(app: AppHandle, title: String) -> Option<Vec<PathBuf>> {
    let files = app
        .dialog()
        .file()
        .set_title(title)
        .add_filter("PDF / CSV", &["pdf", "csv"])
        .add_filter("PDF", &["pdf"])
        .add_filter("CSV", &["csv"])
        .blocking_pick_files()?;
    Some(files.into_iter().filter_map(local_path).collect())
}

/// Asks where to write a CSV export; None if the user cancels.
#[tauri::command(async)]
pub(crate) fn choose_export_target(
    app: AppHandle,
    title: String,
    file_name: String,
) -> Option<PathBuf> {
    app.dialog()
        .file()
        .set_title(title)
        .add_filter("CSV", &["csv"])
        .set_file_name(file_name)
        .blocking_save_file()
        .and_then(local_path)
}
