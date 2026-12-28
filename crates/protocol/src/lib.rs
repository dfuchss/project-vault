//! Types shared by the backend crates and the UI (serde only, builds to wasm).

mod domain;

pub use domain::{
    AccountType, Bank, CategoryKind, allowed_kinds_for_amount, category_allowed_for_amount,
};
