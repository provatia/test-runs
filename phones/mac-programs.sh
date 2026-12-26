#!/usr/bin/env bash
# Compiles what the later runs on macOS take from this one: the kernel, the
# assessment platform, the simulations, and the pages of the interfaces.
set -uo pipefail
cd "$(dirname "$0")/.."
compile() {
  set -e
  cargo build --locked --package provatia-kernel --package provatia-platform --package provatia-programmes
  strip -x target/debug/provatia-kernel target/debug/provatia-platform target/debug/provatia-programmes
  target/debug/provatia-programmes write-simulations "$KEPT/simulations"
  mkdir -p "$KEPT/programs"
  cp target/debug/provatia-kernel target/debug/provatia-platform target/debug/provatia-programmes "$KEPT/programs/"
}
pages() {
  set -e
  crates/provatia-platform/fonts/fetch-fonts.sh
  pnpm install --frozen-lockfile
  pnpm --filter "@provatia/staff-interface..." --filter "@provatia/candidate-interface..." build
  tar czf "$KEPT/pages.tar.gz" packages/*/dist crates/provatia-platform/fonts/fetched
}
(compile) >/tmp/compile.log 2>&1 & compiling=$!
(pages) >/tmp/pages.log 2>&1 & building=$!
wait $compiling; first=$?; tail -3 /tmp/compile.log
wait $building; second=$?; tail -3 /tmp/pages.log
du -sh "$KEPT"/*
exit $((first + second))
