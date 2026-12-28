#!/usr/bin/env bash
# Takes the screenshots of the README (docs/screenshots) from the demo vault, with invented data
# only: the setup of scripts/ui-test.sh (headless, no window on the screen) runs the specs in
# app/ui-tests/screenshots. The pictures are then scaled to 1600 px and recompressed.
#
# Arguments go to `playwright test` (e.g. `-g depot` for one screen).
# Needs ImageMagick (`magick`) besides what scripts/ui-test.sh needs.
set -euo pipefail
cd "$(dirname "$0")/.."
command -v magick >/dev/null || { echo "ImageMagick (magick) is not installed" >&2; exit 1; }

raw=app/ui-tests/output/docs-screenshots
rm -rf "$raw"
scripts/ui-test.sh --config playwright.screenshots.config.js "$@"

mkdir -p docs/screenshots
for file in "$raw"/*.png; do
    magick "$file" -resize '1600x>' -strip -define png:compression-level=9 "docs/screenshots/$(basename "$file")"
done
printf '\n==> %s\n' "screenshots in docs/screenshots"
