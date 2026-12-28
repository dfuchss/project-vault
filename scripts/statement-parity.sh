#!/usr/bin/env bash
# Checks that the Rust import reads real statements exactly like the Kotlin import.
# Usage: scripts/statement-parity.sh <folder with PDF and CSV files>
#
# Privacy: prints file numbers, types and counts only. The parsed data goes to a temporary folder
# that is deleted at the end. Errors of the Kotlin side are not shown, as they could quote a file.
set -euo pipefail

if [[ $# -ne 1 || ! -d "$1" ]]; then
    echo "usage: $0 <folder>" >&2
    exit 2
fi
PROJECT_VAULT_SAMPLES="$(cd "$1" && pwd)"
export PROJECT_VAULT_SAMPLES
cd "$(dirname "$0")/.."

umask 077
PROJECT_VAULT_PARITY_DIR="$(mktemp -d)"
export PROJECT_VAULT_PARITY_DIR
trap 'rm -rf "$PROJECT_VAULT_PARITY_DIR"' EXIT

if ! ./gradlew :core:import:test --tests '*ParityDumpTest*' --rerun -q >/dev/null 2>&1; then
    echo "The Kotlin dump failed (run ./gradlew :core:import:test to see whether it builds)." >&2
    exit 1
fi
cargo test -q -p vault-import --test parity -- --nocapture 2>/dev/null | grep -E '^(#[0-9]+ |[0-9]+ identical)' || true
# Without the pipe, for the exit code.
cargo test -q -p vault-import --test parity >/dev/null 2>&1
