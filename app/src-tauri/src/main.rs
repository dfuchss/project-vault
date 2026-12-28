//! Project Vault desktop entry point.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    project_vault_lib::run();
}
