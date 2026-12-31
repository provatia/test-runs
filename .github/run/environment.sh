#!/usr/bin/env bash
# Prints the environment of the commands and of the caches they start from,
# which must be one, or Cargo compiles everything anew.
cat <<'ENVIRONMENT'
PROVATIA_TEST_DATABASE_URL=postgres://provatia:provatia@127.0.0.1:5433/postgres
PROVATIA_TEST_S3_ENDPOINT=http://127.0.0.1:8334
CARGO_INCREMENTAL=0
CARGO_PROFILE_DEV_DEBUG=0
CARGO_TERM_COLOR=never
NO_COLOR=1
ENVIRONMENT
# The crates of one package, `cargo test -p <crate>`, take their dependencies
# with the features the whole workspace asks of them, so that they are those
# of the cache: a crate alone would compile 10 to 29 of them otherwise. The
# setting is Cargo's own and waits to be stabilised; the first variable lets
# Cargo read it, and leaves the compiler as it is.
cat <<'ENVIRONMENT'
__CARGO_TEST_CHANNEL_OVERRIDE_DO_NOT_USE_THIS=nightly
CARGO_UNSTABLE_FEATURE_UNIFICATION=true
CARGO_RESOLVER_FEATURE_UNIFICATION=workspace
ENVIRONMENT
