//! Declares the app commands so that capabilities, not the mere existence of a handler, decide
//! what the window may call. Keep this list equal to `generate_handler!` in `src/lib.rs` (the
//! `command_manifest_matches_the_handler` test checks it) and grant a new command in
//! `capabilities/main.json` as `allow-<name with dashes>`.

const COMMANDS: &[&str] = &[
    "settings",
    "set_theme",
    "set_language",
    "dismiss_hint",
    "forget_recent_vault",
    "choose_new_vault",
    "choose_vault",
    "create_vault",
    "open_vault",
    "close_vault",
    "vault_status",
];

fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .expect("failed to run tauri-build");
}
