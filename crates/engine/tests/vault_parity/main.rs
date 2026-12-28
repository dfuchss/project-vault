//! The Rust half of `scripts/vault-parity.sh`, which compares both apps on copies of a real vault.
//! `VaultParityTest.kt` writes what Kotlin reads and decides; this reads the same and compares.
//!
//! The vault is private: only the names of the checks and fields, counts and the kinds of
//! differences may be printed. So nothing here may show a value, and a panic only names its line.

// The lint exceptions for tests do not cover their helper functions.
#![allow(clippy::unwrap_used, clippy::print_stdout)]

mod comparison;
mod decisions;
mod results;
mod statements;
mod stored;
mod tables;

use std::{
    env, fs, panic,
    path::{Path, PathBuf},
    sync::Arc,
};

use jiff::civil::Date;
use serde_json::{Map, Value};
use vault_classification::{Embedder, NoopEmbedder};
use vault_engine::Engine;
use vault_store::Vault;

use comparison::Report;

/// Named lists of items, as both sides write them.
type Sections = Map<String, Value>;

/// The folders both sides exchange data in.
struct Exchange {
    kotlin: PathBuf,
    rust: PathBuf,
    today: Date,
    has_statements: bool,
}

impl Exchange {
    fn read(folder: &Path, name: &str) -> Sections {
        serde_json::from_str(&fs::read_to_string(folder.join(name)).unwrap()).unwrap()
    }

    fn write(&self, name: &str, sections: Sections) {
        fs::write(self.rust.join(name), Value::from(sections).to_string()).unwrap();
    }

    fn open(&self, vault: &str, embedder: impl Embedder + 'static) -> Engine {
        let engine = Engine::open(&self.rust.join(vault), Arc::new(embedder)).unwrap();
        engine.with_today(self.today)
    }
}

#[test]
fn rust_reads_and_decides_like_kotlin() {
    masked("before", |exchange, report| {
        let engine = exchange.open("read.pvault", NoopEmbedder);
        let actual = everything(exchange, &engine);
        report.compare(
            "A/B",
            &Exchange::read(&exchange.kotlin, "read.json"),
            &actual,
        );
        engine.close().unwrap();
        decisions::compare(exchange, report);
        if exchange.has_statements {
            statements::import(exchange);
        }
    });
}

#[test]
fn both_apps_read_the_vaults_of_the_other() {
    masked("after", |exchange, report| {
        tables::compare(exchange, report);
        let (kotlin, rust) = (&exchange.kotlin, &exchange.rust);
        report.compare(
            "D",
            &Exchange::read(rust, "kept-read.json"),
            &Exchange::read(kotlin, "rust-kept.json"),
        );
        if exchange.has_statements {
            statements::compare(exchange, report);
        }
    });
}

/// What the vault holds and what the screens show of it.
fn everything(exchange: &Exchange, engine: &Engine) -> Sections {
    let mut sections = stored::read(&Vault::open(engine.path()).unwrap());
    sections.append(&mut results::read(engine, &exchange.rust));
    sections
}

fn masked(phase: &str, body: impl Fn(&Exchange, &mut Report) + panic::RefUnwindSafe) {
    let (Some(folder), Ok(today)) = (
        env::var_os("PROJECT_VAULT_PARITY_DIR"),
        env::var("PROJECT_VAULT_PARITY_TODAY"),
    ) else {
        return;
    };
    if env::var("PROJECT_VAULT_PARITY_PHASE").as_deref() != Ok(phase) {
        return;
    }
    let exchange = Exchange {
        kotlin: Path::new(&folder).join("kotlin"),
        rust: Path::new(&folder).join("rust"),
        today: today.parse().unwrap(),
        has_statements: env::var_os("PROJECT_VAULT_PARITY_STATEMENTS").is_some(),
    };
    // The message of a panic could quote the vault.
    panic::set_hook(Box::new(|info| {
        if let Some(place) = info.location() {
            println!("= stopped at {}:{}", place.file(), place.line());
        }
    }));
    let outcome = panic::catch_unwind(|| {
        let mut report = Report::default();
        body(&exchange, &mut report);
        report.mismatches()
    });
    drop(panic::take_hook());
    let mismatches = outcome.unwrap_or(usize::MAX);
    assert_eq!(mismatches, 0, "checks with a mismatch");
}
