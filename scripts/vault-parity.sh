#!/usr/bin/env bash
# Checks on copies of a real vault that the Rust engine reads, computes and decides like the Kotlin
# app, and that each app can go on with a vault of the other.
# Usage: scripts/vault-parity.sh <vault> [<folder with PDF and CSV statements>]
#
# Privacy: only names of checks and fields, counts and kinds of differences are printed. The vault
# itself is only copied. The copies and everything read from them stay in a temporary folder that is
# deleted at the end, also after a failure. Set PROJECT_VAULT_PARITY_TODAY to compare another day.
set -euo pipefail

if [[ $# -lt 1 || $# -gt 2 || ! -f "$1" || ($# -eq 2 && ! -d "$2") ]]; then
    echo "usage: $0 <vault> [<statement folder>]" >&2
    exit 2
fi
vault="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
unset PROJECT_VAULT_PARITY_STATEMENTS
if [[ $# -eq 2 ]]; then
    PROJECT_VAULT_PARITY_STATEMENTS="$(cd "$2" && pwd)"
    export PROJECT_VAULT_PARITY_STATEMENTS
fi
export PROJECT_VAULT_PARITY_TODAY="${PROJECT_VAULT_PARITY_TODAY:-$(date +%F)}"
cd "$(dirname "$0")/.."

umask 077
PROJECT_VAULT_PARITY_DIR="$(mktemp -d)"
export PROJECT_VAULT_PARITY_DIR
trap 'rm -rf "$PROJECT_VAULT_PARITY_DIR"' EXIT
trap 'exit 130' INT TERM

# The contents and the modification time of the vault and its journal files, as one hash.
fingerprint() {
    local file
    for file in "$vault" "$vault"-wal "$vault"-shm "$vault"-journal; do
        if [[ -e "$file" ]]; then
            shasum -a 256 <"$file"
            perl -e 'print((stat $ARGV[0])[9], "\n")' "$file"
        fi
    done | shasum -a 256
}

copy_vault() {
    local suffix
    cp "$vault" "$1"
    for suffix in -wal -shm -journal; do
        if [[ -e "$vault$suffix" ]]; then cp "$vault$suffix" "$1$suffix"; fi
    done
}

run_kotlin() {
    if ! PROJECT_VAULT_PARITY_PHASE="$1" ./gradlew :app:test --tests '*VaultParityTest*' --rerun -q >/dev/null 2>&1; then
        echo "The Kotlin side failed $1 Rust ran (./gradlew :app:compileTestKotlin shows whether it builds):" >&2
        cat "$PROJECT_VAULT_PARITY_DIR/kotlin/failure.txt" >&2 || true
        exit 1
    fi
}

# Only lines marked with "= " are written by the comparison itself; without any, it did not run.
run_rust() {
    local status=0
    PROJECT_VAULT_PARITY_PHASE="$1" cargo test -q -p vault-engine --features bundled-model --test vault_parity -- \
        --exact "$2" --nocapture >"$PROJECT_VAULT_PARITY_DIR/rust.log" 2>/dev/null || status=1
    sed -n 's/^\.*= //p' "$PROJECT_VAULT_PARITY_DIR/rust.log"
    grep -q '= .* compared' "$PROJECT_VAULT_PARITY_DIR/rust.log" || status=1
    return "$status"
}

before="$(fingerprint)"
mkdir "$PROJECT_VAULT_PARITY_DIR"/{kotlin,rust}
copy_vault "$PROJECT_VAULT_PARITY_DIR/kotlin/untouched.pvault"
for side in kotlin rust; do
    for copy in read kept kept-model fresh fresh-model; do
        copy_vault "$PROJECT_VAULT_PARITY_DIR/$side/$copy.pvault"
    done
done
if [[ "$(fingerprint)" != "$before" ]]; then
    echo "The vault changed while it was copied: close the app and try again." >&2
    exit 1
fi

result=0
run_kotlin before
run_rust before rust_reads_and_decides_like_kotlin || result=1
run_kotlin after
run_rust after both_apps_read_the_vaults_of_the_other || result=1

if [[ "$(fingerprint)" == "$before" ]]; then
    echo "The original vault is unchanged."
else
    echo "THE ORIGINAL VAULT CHANGED." >&2
    result=1
fi
if [[ $result -eq 0 ]]; then echo "No mismatch."; else echo "There are mismatches." >&2; fi
exit $result
