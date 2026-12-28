#!/usr/bin/env bash
# Runs every check the code must pass (also in CI): formatting, the UI build, clippy with the
# workspace lints (native and wasm, warnings are errors) and the tests.
#
# Needs Rust with the wasm32-unknown-unknown target and Trunk.
set -euo pipefail
cd "$(dirname "$0")/.."

step() { printf '\n==> %s\n' "$*"; }

step "rustfmt"
cargo fmt --all --check

# The UI tests' bridge (app/src-tauri/src/ui_bridge.rs) runs any command a test sends; only
# scripts/ui-test.sh may turn it on. Inverted on project-vault, as the plain tree omits repeated
# feature nodes.
step "ui-bridge stays out of the app"
if git ls-files --cached --others --exclude-standard '*Cargo.toml' '*tauri*.conf.json' |
    grep -vx 'app/src-tauri/Cargo.toml' | xargs grep -n 'ui-bridge'; then
    echo "something besides the UI tests turns on project-vault/ui-bridge" >&2
    exit 1
fi
tree=$(cargo tree --locked --target all -e features -i project-vault -p project-vault)
if grep -F 'project-vault feature "ui-bridge"' <<<"$tree"; then
    echo "project-vault's default features turn on ui-bridge (see above)" >&2
    exit 1
fi

# Likewise `update-testing` of the app and the UI, and the updater library's `dev-release-dir`: a
# shipped build with them would install whatever the folder in PROJECT_VAULT_DEV_RELEASE_DIR holds.
step "update-testing stays out of the app"
if git ls-files --cached --others --exclude-standard '*tauri*.conf.json' | xargs grep -n 'update-testing'; then
    echo "tauri.conf.json turns on update-testing" >&2
    exit 1
fi
if grep -F 'project-vault feature "update-testing"' <<<"$tree"; then
    echo "project-vault's default features turn on update-testing (see above)" >&2
    exit 1
fi
tree=$(cargo tree --locked --target all -e features -i vault-ui -p vault-ui)
if grep -F 'vault-ui feature "update-testing"' <<<"$tree"; then
    echo "vault-ui's default features turn on update-testing (see above)" >&2
    exit 1
fi
tree=$(cargo tree --locked --target all -e features -i tauri-plugin-self-update -p project-vault)
if grep -F 'tauri-plugin-self-update feature "dev-release-dir"' <<<"$tree"; then
    echo "project-vault's default features turn on dev-release-dir (see above)" >&2
    exit 1
fi

# The app embeds app/ui/dist, so the UI is built before the app is compiled.
step "trunk build"
(cd app/ui && trunk build)

step "clippy (native)"
cargo clippy --workspace --all-targets -- -D warnings

step "clippy (the app with the UI test bridge)"
cargo clippy -p project-vault --all-targets --features ui-bridge -- -D warnings

step "clippy (wasm UI)"
cargo clippy -p vault-ui --target wasm32-unknown-unknown -- -D warnings

step "tests"
# The UI's pure logic is tested natively, too.
cargo test --workspace

step "all checks passed"
