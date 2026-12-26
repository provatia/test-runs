#!/usr/bin/env bash
# The screen reader suites of docs/testing.md#screen-reader-run, on a machine
# of macOS without Docker, and every phrase that VoiceOver says meanwhile.
set -uo pipefail
cd "$(dirname "$0")/../.."
source places/macos/prepare.sh
pnpm exec playwright install chromium > "$KEPT/logs/playwright.log" 2>&1 || tail "$KEPT/logs/playwright.log"
pnpm --filter @provatia/staff-interface build-gallery > "$KEPT/logs/gallery.log" 2>&1 || tail -40 "$KEPT/logs/gallery.log"
failed=
for package in player candidate-interface staff-interface end-to-end; do
  say "the suite of $package"
  osascript -l JavaScript places/macos/listen.js "$KEPT/spoken-$package.log" &
  listener=$!
  pnpm test-with-kernel pnpm --filter "@provatia/$package" test-screen-reader 2>&1 | tee "$KEPT/logs/suite-$package.log" | tail -400
  [ "${PIPESTATUS[0]}" = 0 ] || failed="$failed $package"
  kill $listener
  wc -l "$KEPT/spoken-$package.log"
done
for results in packages/*/test-results tools/*/test-results; do
  [ -d "$results" ] && mkdir -p "$KEPT/results" && cp -R "$results" "$KEPT/results/$(basename "$(dirname "$results")")"
done
say "failed:${failed:- none}"
[ -z "$failed" ]
