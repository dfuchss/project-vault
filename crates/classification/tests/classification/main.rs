//! The behaviour of the classifiers, also compared with fixed reference data (`golden`).

// Clippy exempts only `#[test]` functions from these lints, not the helpers they call.
#![allow(clippy::unwrap_used, clippy::print_stdout)]

mod comparison;
mod embedding_classifier;
mod golden;
#[cfg(feature = "bundled-model")]
mod golden_model;
mod rule_engine;
mod statistical_classifier;
mod support;
