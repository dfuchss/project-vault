//! Connects the self-install library to the app, whose release files come without an installer:
//! on request it adds the app to the app menu (Linux) or Start menu (Windows). Debug builds offer
//! nothing, and their UI shows a fixed state.

use tauri::Runtime;
use tauri::plugin::TauriPlugin;
use tauri_plugin_self_install::Builder;

/// The installer. The app takes no file or link as an argument, so it registers none.
pub(crate) fn plugin<R: Runtime>() -> TauriPlugin<R> {
    Builder::new()
        // tauri.linux.conf.json has a lowercase product name for the AppImage.
        .name("Project Vault")
        .comment("A local-first, privacy-first personal finance analyzer.")
        .categories(["Office", "Finance"])
        .icon(include_bytes!("../icons/32x32.png"))
        .icon(include_bytes!("../icons/128x128.png"))
        .icon(include_bytes!("../icons/128x128@2x.png"))
        .icon(include_bytes!("../icons/icon.png"))
        .build()
}
