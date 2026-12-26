#!/usr/bin/env bash
# The screen reader suites of docs/testing.md#screen-reader-run, on a machine
# of macOS without Docker. Nothing else speaks to VoiceOver meanwhile: a
# question that reaches it as a test ends it would start it again.
set -uo pipefail
cd "$(dirname "$0")/../.."
source places/macos/prepare.sh
pnpm exec playwright install chromium > "$KEPT/logs/playwright.log" 2>&1 || tail "$KEPT/logs/playwright.log"
pnpm --filter @provatia/staff-interface build-gallery > "$KEPT/logs/gallery.log" 2>&1 || tail -40 "$KEPT/logs/gallery.log"
if [ -n "${ALL:-}" ]; then
  node places/macos/hear-all.mjs || exit 1
fi
failed=
for package in ${PACKAGES:-player candidate-interface staff-interface end-to-end}; do
  say "the suite of $package"
  pnpm test-with-kernel pnpm --filter "@provatia/$package" test-screen-reader 2>&1 | tee "$KEPT/logs/suite-$package.log" | tail -400
  [ "${PIPESTATUS[0]}" = 0 ] || failed="$failed $package"
done
for results in packages/*/test-results tools/*/test-results; do
  [ -d "$results" ] && mkdir -p "$KEPT/results" && cp -R "$results" "$KEPT/results/$(basename "$(dirname "$results")")"
done
say "failed:${failed:- none}"
[ -z "$failed" ]
