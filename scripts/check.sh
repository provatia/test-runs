#!/usr/bin/env bash
# Every check of the repository that needs neither a database, a browser, nor
# a running kernel: formats, lints, types, documentation, the licences and
# the layers of the crates, the specs, the conventions of scripts/check-*.ts,
# and the testing programmes. CI runs the parts a change needs, and checks the
# programmes with the tests of the crates.
#
# Usage: scripts/check.sh [crates | code | documents]
#   crates     what compiles the crates
#   code       the rest but the testing programmes, which holds those of
#   documents  what a change of documents alone can fail
set -euo pipefail
cd "$(dirname "$0")/.."

crates() {
  cargo fmt --all --check
  # The advisories, which change while nothing here does, are for
  # .github/workflows/dependencies.yml.
  cargo deny --locked check bans licenses sources
  cargo clippy --workspace --all-targets --locked -- -D warnings
  # --all-targets leaves out the tests that need a running kernel.
  cargo clippy --locked --package provatia-kernel-client --package provatia-lti-tool \
    --package provatia-platform --test against_kernel -- -D warnings
  RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked
}

code() {
  pnpm build
  pnpm run --no-bail '/^(check-(?!programmes$).*|lint|test)$/'
}

documents() {
  pnpm build
  pnpm run --no-bail '/^check-(?!(bundle-size|component-styles|gallery|programmes|types|unused)$)/'
}

if (($# > 0)); then
  "$1"
else
  crates
  pnpm check-programmes
  code
fi
