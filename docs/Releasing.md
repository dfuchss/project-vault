# Releasing

Release builds update themselves from the repository's GitHub Releases through [tauri-self-update](https://github.com/dfuchss/tauri-self-update), so every release has to contain the files the updater looks for, named the way it expects.

## Before the first release of the Rust app

1. **tauri-self-update:** release a version with `Builder::manual_checks_only`, raise both tags in the workspace `Cargo.toml` to it, delete the `[patch]` block below them and run `cargo update -p tauri-plugin-self-update -p tauri-self-update-leptos`. Until then CI cannot build the app: the patch points to a folder beside the repository.
2. **Workflows:** delete the Kotlin ones (`_package.yml`, `build.yml`, `check.yml`, `release.yml`, and `.github/scripts/build-appimage.sh`), then rename `rust-check.yml` to `check.yml` and `rust-release.yml` to `release.yml`, with the `name:` in each. Required status checks of the branch protection change with the names: `check / Check macOS arm64`, `check / Check Linux x86_64`, `check / Check Windows x86_64`.
3. **Notices:** drop the section about the Kotlin app from `THIRD_PARTY_NOTICES.md`. `crates/classification/EMBEDDING_MODEL_NOTICE.txt` stays; its twin goes with `core/`.
4. Start the release workflow by hand once (a dry run) and try the files.

## How the update works

The app never asks GitHub by itself (`manual_checks_only` in `app/src-tauri/src/updates.rs`): no check at the start and no timer. *Check now* in About Project Vault asks `https://api.github.com/repos/dfuchss/project-vault/releases/latest`. A newer release's file for the running machine is then downloaded, checked against the release's `SHA256SUMS` and staged next to the installation. A dot on the info button shows that an update waits, also after the next start. *Quit and update* (on macOS *Restart and update*) quits the app like the menu's Quit does, which closes the vault; then the app itself, started again as `project-vault --project-vault-apply-update`, swaps the installations. Releases are unsigned: the checksums guard against broken or swapped downloads, not against a compromised release.

Drafts and pre-releases are never offered. While there is no other release, a check ends with "Update failed: GitHub: http status: 404". The repository must stay public, as the updater asks without a token.

Debug builds, and with them the UI tests, have no updater: their UI shows the library's offline status, where *Check now* does nothing. Only the feature `update-testing` (below) changes that; `scripts/check.sh` makes sure no default turns it on.

## What a release contains

The tag is `vX.Y.Z` and equals `version` in the workspace `Cargo.toml` (`tauri.conf.json` has no version of its own and inherits it). Pre-release versions (`1.0.0-rc.1`) turn the updater off in that build.

| Asset | Content | Updates itself when |
|---|---|---|
| `project-vault-macos-arm64.zip`, `project-vault-macos-x86_64.zip` | `Project Vault.app`, zipped with `ditto` | it lies in `/Applications` or `~/Applications` |
| `project-vault-linux-x86_64.AppImage`, `project-vault-linux-aarch64.AppImage` | the AppImage | it runs as the AppImage, in a folder the user may write to |
| `project-vault-linux-x86_64`, `project-vault-linux-aarch64` | the plain binary; needs WebKitGTK 4.1 from the system | it runs as that binary, in a folder the user may write to |
| `project-vault-windows-x86_64.exe` | the portable executable, no installer | it runs as that file, in a folder the user may write to |
| `SHA256SUMS` | `sha256sum` output over all of the above | — |

- **The embedding model** (about 135 MB) is compiled in: `build.features` in `tauri.conf.json` turns on `bundled-model` for every `cargo tauri build`. The build downloads it from Hugging Face at a fixed commit and checks its SHA-256, unless it lies in `models/multilingual-e5-small`. ONNX Runtime comes prebuilt with `ort`. There is none for Intel Macs, so that build has no suggestions by meaning.
- **The notices** (`THIRD_PARTY_NOTICES.md` and the license of the model) are compiled into the UI and shown in About Project Vault, so the single-file builds carry them, too.
- **Oldest systems:** macOS 14 (`minimumSystemVersion`, which the Tauri CLI also makes the deployment target). Linux needs the glibc of the build machine, Ubuntu 24.04: 2.39. Windows needs the WebView2 Runtime and the Visual C++ Redistributable.

## Building a release

The shared workflow `tauri-build.yml` of [dfuchss/actions](https://github.com/dfuchss/actions/wiki/Tauri-Workflows) builds these files, checks the tag against the Cargo version and the bundle identifier, writes `SHA256SUMS` and publishes the release. `.github/workflows/rust-release.yml` calls it for every `v*` tag; started by hand, it is a dry run that keeps the files as a workflow artifact.

The release notes are the version's section of `CHANGELOG.md` plus `.github/release-install.md` (`{{tag}}` stands for the tag). Without such a section the release fails.

1. Set `version` in the workspace `Cargo.toml` and let `Cargo.lock` follow.
2. Move the `## [Unreleased]` entries of `CHANGELOG.md` under a new `## [X.Y.Z] - YYYY-MM-DD` heading, leave an empty `## [Unreleased]` above it and update the link references at the bottom.
3. Run `scripts/check.sh` and `scripts/ui-test.sh`, commit and push to `main`.
4. Create a signed tag and push it: `git tag -s vX.Y.Z -m "vX.Y.Z"`, `git push origin vX.Y.Z`.
5. Check the published GitHub Release: files, `SHA256SUMS`, the notes, and that it is marked as the latest.

## Trying an update by hand

Builds with the feature `update-testing` have the updater in debug builds, too, and honour `PROJECT_VAULT_DEV_RELEASE_DIR`, a folder to update from instead of GitHub. Shipped builds never have the feature: the folder brings its own `SHA256SUMS`, so whoever could set the variable could make the app install anything.

The folder holds what a release holds, plus the `release.json` of GitHub's `releases/latest` answer (`tag_name`, `html_url`, `assets` with `name`, `browser_download_url` and `size`); every download URL is served from the file named like its last path segment. Give the installed build a lower version than the one in the folder, then either

- a debug build: `(cd app/ui && trunk serve --features update-testing)`, then `cargo build -p project-vault --features update-testing` and `PROJECT_VAULT_DEV_RELEASE_DIR=<folder> target/debug/project-vault`. It keeps its settings and the updater's state in a folder of its own (or in `PROJECT_VAULT_CONFIG_DIR`); or
- a bundle: `(cd app/src-tauri && cargo tauri build --bundles app --features update-testing)`, installed in `/Applications`, started as `PROJECT_VAULT_DEV_RELEASE_DIR=<folder> "/Applications/Project Vault.app/Contents/MacOS/project-vault"`. **It uses your real settings folder and opens your last vault.**
