//! Project Vault UI: Leptos client-side rendering, built by Trunk. A library with a tiny binary,
//! so that the components a screen has not used yet are public items, not dead code.

// Leptos' `#[component]` generates `pub` props structs inside restricted modules.
#![allow(unreachable_pub)]
// Component props are taken by value, as `#[component]` requires.
#![allow(clippy::needless_pass_by_value)]
// Signals are handles; only debug builds make them large, with the place they were created at.
#![allow(clippy::large_types_passed_by_value)]

mod about;
pub mod api;
pub mod components;
pub mod format;
mod frame;
#[cfg(debug_assertions)]
mod gallery;
pub mod i18n;
mod picker;
mod screens;
mod state;
mod tauri;
mod vault_data;

use crate::about::{About, AboutDialog};
use crate::components::toast::ToastStack;
use crate::frame::Frame;
use crate::picker::VaultPicker;
use crate::state::Shell;
use leptos::prelude::*;

/// Mounts the UI into the page.
pub fn run() {
    components::tooltip::install();
    #[cfg(debug_assertions)]
    if gallery::requested() {
        mount_to_body(gallery::Gallery);
        return;
    }
    mount_to_body(App);
}

/// The vault picker, or the frame around the screens once a vault is open.
#[component]
fn App() -> impl IntoView {
    let shell = Shell::provide();
    shell.load();
    About::provide(shell);
    view! {
        <Show when=move || shell.loaded.get()>
            <Show when=move || shell.vault.with(Option::is_some) fallback=VaultPicker>
                <Frame />
            </Show>
        </Show>
        <AboutDialog />
        <ToastStack />
    }
}
