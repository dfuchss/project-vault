//! The application logic on top of an open vault. One method of [`Engine`] serves one command of
//! the UI: it takes and returns the types of `vault-protocol`, and an error is a code that the UI
//! puts into words.

mod accounts;
mod bulk;
mod catalog;
mod categories;
mod convert;
mod corrections;
mod dashboard;
mod depot;
mod engine;
mod error;
mod explain;
mod export;
mod imports;
mod lookup;
mod models;
mod quotes;
mod rerun;
mod rules;
mod rules_pass;
mod seeding;
mod settings;
mod suggestions;
mod transactions;
mod vectors;

pub use accounts::account_offers;
pub use engine::Engine;
pub use error::EngineResult;
pub use vault_protocol::EXPORT_COLUMNS;
