<p align="center">
  <img src="app/ui/assets/app-icon.png" width="120" alt="Project Vault logo">
</p>

<h1 align="center">Project Vault</h1>

**Local-first, privacy-first personal finance analyzer for the desktop.**

Import your own bank statements, get on-device categorization, spending analysis and
cash-flow forecasts — with **no bank connection** and all your data in a single portable file.

Think *Finanzguru*, but your data stays on your machine.

<p align="center">
  <a href="https://fuchss.org/projects/project-vault/"><b>Website</b></a> ·
  <a href="#features">Features</a> ·
  <a href="#getting-started">Getting started</a> ·
  <a href="#privacy">Privacy</a>
</p>

![Project Vault dashboard](docs/screenshots/dashboard.png)

---

## Why it's different

- **No bank connection.** No PSD2, no screen-scraping, no cloud account. You import the PDF
  statements your bank already gives you.
- **On-device AI.** Transactions are categorized locally with rules + a bundled multilingual
  embedding model. Nothing is sent anywhere. (An optional local-LLM tier is on the roadmap, not yet
  built — see below.)
- **One portable vault.** Everything — profiles, accounts, transactions, categories, learned
  rules — lives in a single `*.pvault` SQLite file you can copy between your own devices.
- **Household-ready.** Multiple profiles and joint accounts from the start.
- **Native desktop.** A Tauri app: a Rust core with its interface in the system's own web view — no
  bundled browser or runtime, no server. Installed on a Mac it takes about 167 MB, most of it the
  language model that keeps the categorization on your device.

## Features

- **Statement import** with **PDF** (the primary path) and **CSV** exports flowing through one
  pipeline, so the balance check, de-dup and persistence are identical either way. **Import several
  files at once** with a single review step, or simply **drop them on the window**.
  - **PDF** — a coordinate-aware extractor with per-bank templates: **DKB** giro / Tagesgeld and
    credit-card statements, and **ING** Depot. Extensible to more banks.
  - **CSV** — **DKB** "Umsatzliste" (giro + Tagesgeld) and credit-card exports, plus the **ING**
    "Depotübersicht".
  - **Routed by account type** — a credit-card statement can't be mis-filed into a Girokonto; the
    add-account dialog offers only the account types a bank has a parser for and shows what each accepts.
  - Giro / credit-card statements get a **balance-integrity check** (opening + Σ = closing). CSV
    exports carry no opening balance, so they're shown as *not verifiable* rather than failing.
  - **Depot (Wertpapiere)** snapshots — dated holdings with market values, ISIN/WKN.
  - **De-duplication** of overlapping / re-uploaded statements — a content hash for same-source
    re-imports plus a source-independent key, so a CSV imported now and the bank's PDF later
    de-duplicate against each other.
  - Each import is a **batch** you can remove again, undoing exactly the rows it added.
- **Classification**
  - Tier 1 — deterministic keyword **rules** (seed catalog + rules you teach it).
  - Tier 2 — two models that only *suggest* categories to review: a small **statistical** model
    trained on your own bookings, and **embeddings** (bundled ONNX model) that compare meanings. The
    embeddings are missing on Macs with an Intel processor.
  - A **Review** inbox collects what is still open across all accounts. It can be filed with the
    **keyboard** alone, or many bookings at once, with undo.
  - Corrections are **learned**: fixing a merchant writes a rule and, with your confirmation,
    applies to that merchant's other transactions.
  - The category picker is **filtered by amount sign** — a credit can only be income/transfer, a
    debit only expense/transfer. You can add, change and delete your own categories, and
    disable built-in expense categories you don't need.
  - The **Classification** screen lists every rule with its number of matches, tunes the models,
    **explains** why a booking got its category and runs the classification again.
- **Profiles & accounts** — multiple household profiles with a filtering sidebar, a **Manage
  profiles** dialog (rename / delete), and inline **owner editing** to assign an account to one or
  more profiles (joint = several).
- **Live securities prices (opt-in)** — for Depot accounts, look up current prices by **ISIN** at
  Börse Frankfurt / Xetra and revalue each position (`quantity × price`), so the portfolio can be
  valued *now* instead of only as of the last Depotauszug. Off by default, enabled per account behind
  a consent dialog, and fetched **only when you press refresh** — there is no background, automatic
  or scheduled update. Each refresh is stored as its own dated snapshot you can delete again; your
  imported statement is never modified. Positions that can't be priced safely — percent-quoted bonds,
  non-EUR holdings, anything without an ISIN — keep their statement value rather than being guessed
  at. See [Privacy](#privacy) for exactly what leaves the machine.
- **Dashboard** — net worth, income/expense, spending by category and monthly cash flow, with a
  **period selector** (rolling months, a year, a month or any range).
- **Recurring detection & forecasting** — finds salary/rent/subscriptions and projects the next
  months, including "freely available" income. Transfers are excluded; you can **rename or hide** any
  detected series or **add your own** (picked from an existing counterparty). The forecast rolls your
  net worth forward and estimates **non-fixed spending as ø ± 1σ** from the last 12 months, drawing a
  **cone of uncertainty** around the projected balance and warning if you could run negative.
- **Charts** — a spending donut whose categories open their bookings, and a net cash-flow trend (green
  above the zero baseline, red below) over income and expense, readable month by month with the mouse
  or the keyboard, or as a table.
- **Provenance & reversibility** — every entry traces back to its source file, statement period and
  import time; any import can be undone.
- **Fits your desktop** — English and German, a **theme toggle** (System → Light → Dark, persisted),
  and it **reopens the vault** you had open when you last quit.

## Screens

**Transactions** — categorized rows with editable categories, search/filter, and an import-history
panel where any statement can be undone. Every transaction traces back to its source file.

![Transactions view](docs/screenshots/transactions.png)

**Classification** — every rule that files your transactions, built-in and learned, with how many
transactions it matches. The other tabs tune the models, explain single decisions, run the
classification again and manage the categories.

![Classification view](docs/screenshots/classification.png)

**Depot** — dated holdings snapshots with market values, ISIN/WKN, and the same provenance trail.
Quantity, price and value line up as a proper grid; with live prices enabled, each repriced position
also shows the time of the quote it was valued at.

![Depot view](docs/screenshots/depot.png)

**Forecast** — your net worth rolled forward six months. The central line subtracts fixed bills *and*
your average variable spending; the shaded **± 1σ cone** shows the expected range (hover any month for
its expected min/max), and a warning appears if the balance could dip below zero.

![Forecast view](docs/screenshots/forecast.png)

## Supported banks & account types

The bank decides how a statement is parsed, so an account is created for a **bank + account type**
picked from this table — never a hand-typed bank. Imports are then routed by both, so a statement can
only be filed into a compatible account.

| Account type | Bank | PDF | CSV |
|---|---|:--:|:--:|
| **Girokonto** (GIRO) | DKB | ✅ Kontoauszug | ✅ Umsatzliste |
| **Tagesgeld** (TAGESGELD) | DKB | ✅ Kontoauszug | ✅ Umsatzliste |
| **Kreditkarte** (KREDITKARTE) | DKB (VISA) | ✅ Abrechnung | ✅ Umsatzliste |
| **Depot** (DEPOT) | ING | ✅ Depotauszug | ✅ Depotübersicht |

The template system is extensible — more banks and layouts can be added without touching the import
pipeline, balance check or de-duplication.

## Getting started

Ready-made builds for macOS, Windows and Linux are on the
[releases page](https://github.com/dfuchss/project-vault/releases), with installation notes for each
system. The files come without an installer: **About Project Vault** can add the app to the Start menu (Windows) or
the app menu (Linux), and only when you click.

To build it yourself you need [Rust](https://rustup.rs) through `rustup` (it installs the toolchain
and the `wasm32-unknown-unknown` target named in `rust-toolchain.toml`), the
[system packages Tauri needs](https://tauri.app/start/prerequisites/), Trunk and the Tauri CLI:

```sh
cargo install --locked trunk tauri-cli

(cd app/src-tauri && cargo tauri dev)                  # run the app with live reload
scripts/check.sh                                       # formatting, lints and all tests
scripts/ui-test.sh                                     # click-through tests, headless (needs Node.js)
(cd app/src-tauri && cargo tauri build --bundles app)  # Project Vault.app (macOS)
```

`cargo tauri dev` and `cargo tauri build` compile the embedding model (~128 MB) into the app. It is
downloaded from Hugging Face at a fixed commit and verified against its checksum, unless the files
already lie in `models/multilingual-e5-small`. A debug build keeps its settings in a folder of its own.
`scripts/screenshots.sh` renews the pictures on this page from an invented household. How releases are
built is described in [`docs/Releasing.md`](docs/Releasing.md).

On first launch you'll get a **vault picker**: create a new `*.pvault`, add profiles and accounts,
then import a statement PDF and review the parsed rows before committing.

## Architecture

A Cargo workspace: the logic lives in libraries without any user interface, the app is a thin layer
on top.

| Part | Responsibility |
|---|---|
| `app/ui` | The interface (Leptos, compiled to WebAssembly) — vault picker, accounts and profiles, transactions with a provenance inspector, review inbox, Depot view, dashboard, classification, import review. |
| `app/src-tauri` | The Tauri app — window, menu, file dialogs, machine-local settings, updates, and the commands the interface calls. |
| `app/ui-tests` | Click-through tests (Playwright) of the interface against the real commands, and the screenshots. |
| `crates/engine` | The application logic on top of an open vault, one method per command: imports, classification runs, corrections, dashboard, live prices. |
| `crates/protocol` | The types that commands and interface share, and the few rules both need, such as which categories fit an amount. |
| `crates/store` | The portable vault: a SQLite file with a frozen format that all app versions share. |
| `crates/import` | PDF text extraction and a CSV reader, per-bank templates (DKB giro/Tagesgeld/credit-card, ING Depot in both PDF and CSV), balance/depot checks, cross-source de-dup. |
| `crates/classification` | Rules engine, seed catalog, the statistical model and the embeddings (ONNX Runtime). |
| `crates/analytics` | Income/expense, spending by category, monthly cash flow, recurring detection and forecasts. |
| `crates/quotes` | The live prices: current securities prices by ISIN from Börse Frankfurt/Xetra. Any failure means "no price", never an error. Plus the pure `quantity × price` repricing math. |

**Toolchain:** Rust (pinned in `rust-toolchain.toml`) · Tauri 2 · Leptos 0.8 with Trunk · SQLite
through rusqlite · lopdf · ONNX Runtime through ort · Playwright for the UI tests.

More detail: [`docs/CLASSIFICATION.md`](docs/CLASSIFICATION.md) for the classification &
re-classification strategy, and [`docs/FORECASTING.md`](docs/FORECASTING.md) for recurring detection
and the cash-flow forecast (including the ± 1σ uncertainty cone).

## Conventions

- **Money is stored as integer minor units (cents)** — never floats.
- Entity IDs are `TEXT` UUIDs; enums persist by `name`.
- **Never commit real financial data.** `*.pvault` files (and local sample/model directories) are
  gitignored; tests use synthetic data only.

## Roadmap

Not built yet, but planned:

- **Classification Tier 3** — an *optional*, opt-in local **Ollama** LLM pass for the ambiguous
  remainder that rules and embeddings don't place confidently. The app is fully functional without it,
  and it would talk only to `localhost`.
- More bank PDF/CSV templates and an interactive template editor.
- **Cost basis and gains** for Depot positions — the ING Depotauszug carries an *Einstandskurs* that
  isn't imported yet; with it, live prices could show absolute and percentage return, not just a
  current value.
- **Live prices for non-EUR positions**, which currently keep their statement value because the quote
  source carries no currency and converting on a guess would be worse than not converting.

## Privacy

Project Vault makes **no network calls** to import, categorize or analyze your data — the embedding
model is bundled and runs on the CPU, and there is no bank connection, sync or cloud. Your vault file
is yours — back it up, move it, delete it. There is no telemetry, no analytics and no account.

**There are exactly two exceptions, and both wait for your click.**

**Live securities prices** are off by default and enabled per Depot account behind a consent dialog
that states exactly what happens. Once enabled, and only when you press refresh:

- **What is sent:** the **ISIN** of each holding — a public identifier for the security itself, to
  `api.boerse-frankfurt.de`. One request per position. (This does tell that venue *which* securities
  you hold, though not how many or what they're worth — which is why it's a choice, not a default.)
- **What is never sent:** amounts, quantities, security names, balances, account names, IBANs,
  profiles, or anything else from your vault.
- **When:** only on your click. There is no background, automatic, scheduled or on-open fetch.
- **No account or API key** is involved, and an account that hasn't opted in never reaches the
  network at all.

**The update check** runs only when you click *Check now* in *About Project Vault*, never at the start
or on a timer. It asks GitHub for the latest release of this repository and, if there is a newer one,
downloads it and its checksums from there. GitHub sees what any download shows it: your IP address, the
app's name and version. Nothing from your vault or your settings is sent.

Use neither and the app stays fully offline. (The planned Ollama tier above would run locally, talking
only to `localhost`.)

## Credits & licensing

Project Vault is licensed under the **GNU GPL v3** ([`LICENSE.md`](LICENSE.md)).

On-device categorization (Tier 2) uses the **`multilingual-e5-small`** embedding model
([`Xenova/multilingual-e5-small`](https://huggingface.co/Xenova/multilingual-e5-small), an ONNX build
of [`intfloat/multilingual-e5-small`](https://huggingface.co/intfloat/multilingual-e5-small) by Wang
et al., Microsoft), bundled and redistributed under the **MIT License**. Its license text ships with
the app, and full attribution for it and the other third-party libraries is in
[`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md).
