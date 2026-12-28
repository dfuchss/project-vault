//! Synthetic vaults for the UI tests and the README screenshots, built through the engine as a
//! user would: profiles, accounts, imports of bank exports and corrections. Everything is
//! invented, and everything is the same every time, as seen on [`TODAY`].

mod household;
mod large;
mod quotes;
mod statements;

use std::{fs, path::Path, sync::Arc};

use jiff::civil::{Date, date};
use vault_classification::NoopEmbedder;
use vault_engine::Engine;
use vault_protocol::{AccountType, Bank, NewAccountInput};

pub(crate) use quotes::StubQuotes;

/// The day the demo vaults are seen on; the UI tests' backend takes it for today.
pub(crate) const TODAY: Date = date(2026, 7, 31);

/// Writes the vault `kind` (`demo` or `large`) to `path`, which must not exist.
pub(crate) fn write(kind: &str, path: &Path) -> Result<(), String> {
    if path.exists() {
        return Err(format!("{} exists already", path.display()));
    }
    // Without the embedding model, so that the suggestions do not depend on the build.
    let engine = Engine::create(path, Arc::new(NoopEmbedder))
        .map_err(failed)?
        .with_today(TODAY);
    let folder = path.with_extension("statements");
    fs::create_dir_all(&folder).map_err(failed)?;
    match kind {
        "demo" => household::fill(&engine, &folder)?,
        "large" => large::fill(&engine, &folder)?,
        _ => return Err(format!("no demo vault {kind}")),
    }
    fs::remove_dir_all(&folder).map_err(failed)?;
    engine.close().map_err(failed)
}

fn failed(error: impl std::fmt::Debug) -> String {
    format!("the demo vault failed: {error:?}")
}

/// Adds an account and returns its id.
fn account(
    engine: &Engine,
    name: &str,
    account_type: AccountType,
    owners: &[&String],
) -> Result<String, String> {
    let bank = if account_type == AccountType::Depot {
        Bank::Ing
    } else {
        Bank::Dkb
    };
    let iban = match account_type {
        AccountType::Giro => "DE02120300000000202051",
        AccountType::Tagesgeld => "DE02100500000054540402",
        AccountType::Kreditkarte | AccountType::Depot => "",
    };
    let input = NewAccountInput {
        name: name.to_owned(),
        bank,
        account_type,
        iban: iban.to_owned(),
        owner_ids: owners.iter().map(|&owner| owner.clone()).collect(),
    };
    engine.add_account(&input).map_err(failed)
}

/// Writes `text` as the file `name` in `folder` and imports it into the account.
fn import(
    engine: &Engine,
    folder: &Path,
    account_id: &str,
    name: &str,
    text: &str,
) -> Result<(), String> {
    let file = folder.join(name);
    fs::write(&file, text).map_err(failed)?;
    let review = engine
        .review_import(account_id, &[file], &|_| ())
        .map_err(failed)?;
    if !review.failures.is_empty() {
        return Err(failed(review.failures));
    }
    engine.commit_import(review.id, &|_| ()).map_err(failed)?;
    Ok(())
}
