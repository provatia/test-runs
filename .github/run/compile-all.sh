#!/usr/bin/env bash
# Compiles every program and every test of the workspace into target/, and
# records there which content of each file it was compiled from.
set -euo pipefail
"$(dirname "$0")/source-times.sh"
cargo test --workspace --locked --no-run
cargo test --locked --no-run --package provatia-kernel-client --package provatia-lti-tool \
  --package provatia-platform --test against_kernel
cargo build --workspace --locked
git ls-tree -r HEAD | sort > target/sources
