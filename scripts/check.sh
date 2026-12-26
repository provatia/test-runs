#!/usr/bin/env bash
# Every check of the repository that needs neither a database, a browser, nor
# a running kernel: formats, lints, types, documentation, the licences and
# the layers of the crates, the specs, the conventions of scripts/check-*.ts,
# and the testing programmes. CI runs the parts a change needs, checks the
# programmes with the tests of the crates, and leaves the licences and the
# layers to .github/workflows/dependencies.yml, which a change of what they are
# read from starts, and which asks for the advisories too.
#
# Usage: scripts/check.sh [crates | code | documents]
#   crates     what compiles the crates
#   documents  what a change of documents alone can fail
#   code       the same, and what the scripts and the npm packages are held to
set -euo pipefail
cd "$(dirname "$0")/.."

failed=0
# Runs a check, and goes on where it fails, so that one run tells of every fault.
try() {
  "$@" || failed=1
}

crates() {
  # Cargo's own warnings count too, such as that of a dependency nothing uses.
  export CARGO_BUILD_WARNINGS=deny
  try cargo fmt --all --check
  try cargo clippy --workspace --all-targets --locked
  # --all-targets leaves out the tests that need a running kernel.
  try cargo clippy --locked --package provatia-kernel-client --package provatia-lti-tool \
    --package provatia-platform --test against_kernel
  try cargo doc --workspace --no-deps --document-private-items --locked
}

code() {
  try pnpm build
  try pnpm run --no-bail '/^(check-(?!programmes$).*|lint|test)$/'
}

documents() {
  try pnpm build
  try pnpm run --no-bail '/^(check-(?!(api-conventions|bundle-size|component-styles|gallery|licences|programmes|secret-types|types|unused)$).*|test)$/'
}

if (($# > 0)); then
  "$1"
else
  # Without the advisories, which change while nothing here does.
  try cargo deny --locked check bans licenses sources
  crates
  try pnpm check-programmes
  code
fi
((failed == 0))
