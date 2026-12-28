//! Tests of the vault through its public API.

// The lint exception for tests does not cover their helper functions.
#![allow(clippy::unwrap_used)]
// `is_empty()` reads better than comparing with a typed empty array.
#![allow(clippy::assert_is_empty)]

mod accounts;
mod categories;
mod depot;
mod old_vaults;
mod reference_vault;
mod rules_and_settings;
mod support;
mod transactions;
mod vault_file;
