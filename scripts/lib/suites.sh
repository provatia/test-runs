# The suites that need a running kernel, which the scripts that start one
# run by sourcing this file after bounds.sh and secret.sh.
# shellcheck shell=bash

# The URL of the database $1 of this run, as its owner.
database_url() {
  echo "postgres://${run}_$1:$owner_password@${server#*@}/${run}_$1"
}

# The databases of this run, on the PostgreSQL of the local services.
server=postgres://provatia:provatia@127.0.0.1:5433
run=provatia_run_$(secret | cut -c 1-16)
export PROVATIA_TEST_DATABASE_URL=$server/postgres
owner_password=$(secret)
PROVATIA_LTI_DATABASE_URL=$(database_url lti)
PROVATIA_PLATFORM_DATABASE_URL=$(database_url platform)
export PROVATIA_LTI_DATABASE_URL PROVATIA_PLATFORM_DATABASE_URL

# Creates a database of this run for each name, with an owner of that name
# who is no superuser, as an installation has it (docs/kernel.md,
# "Installation"): the services of every suite do without those rights. The
# services' roles that the server has already are granted to the owner as
# PostgreSQL grants a role to the user who creates it. Those of the LTI tool
# and the assessment platform that it lacks are created at once, by the
# migrations: a suite would create them as another user, and only who
# creates a role, or is granted it so, may grant it. What the runs that
# were killed left is removed in the background. A session of psql holds an
# advisory lock on the run's name until this script, and what it started, has
# ended, however it ends: a run whose lock is free has ended.
create_databases() {
  local name locked
  locked=$(mktemp)
  exec 8> >(psql_session >"$locked")
  cat >&8 <<SQL
SELECT 'locked' FROM pg_advisory_lock(hashtextextended('$run', 0));
SELECT format('DROP DATABASE IF EXISTS %I WITH (FORCE)', datname) FROM pg_database
WHERE datname ~ '^provatia_run_[0-9a-f]{16}_' AND datname NOT LIKE '$run%'
  AND pg_try_advisory_lock(hashtextextended(substring(datname FROM '^provatia_run_[0-9a-f]{16}'), 0)) \\gexec
SELECT format('DROP ROLE IF EXISTS %I', rolname) FROM pg_roles
WHERE rolname ~ '^provatia_run_[0-9a-f]{16}_' AND rolname NOT LIKE '$run%'
  AND pg_try_advisory_lock(hashtextextended(substring(rolname FROM '^provatia_run_[0-9a-f]{16}'), 0)) \\gexec
SQL
  wait_for 60 test -s "$locked"
  rm "$locked"
  for name; do
    psql_session --set=ON_ERROR_STOP=1 <<SQL
CREATE ROLE ${run}_$name LOGIN CREATEROLE PASSWORD '$owner_password';
SELECT format('GRANT %I TO ${run}_$name WITH ADMIN TRUE, INHERIT FALSE, SET FALSE', rolname) FROM pg_roles
WHERE rolname LIKE 'provatia\\_%' AND NOT rolcanlogin \\gexec
CREATE DATABASE ${run}_$name OWNER ${run}_$name;
SQL
    if [[ -n ${PROVATIA_TEST_DATABASE_CLOCK_SHIFT:-} ]]; then
      {
        echo "\\connect ${run}_$name"
        echo "SET test.clock_shift = '$PROVATIA_TEST_DATABASE_CLOCK_SHIFT';"
        cat tools/provatia-service-testing/src/shifted_clock.sql
      } | psql_session --set=ON_ERROR_STOP=1
    fi
  done
  target/debug/provatia-lti-tool migrate >/dev/null
  target/debug/provatia-platform migrate >/dev/null
}

drop_databases() {
  local name
  for name; do
    database "DROP DATABASE IF EXISTS ${run}_$name WITH (FORCE)" || true
    database "DROP ROLE IF EXISTS ${run}_$name" || true
  done
}

# Runs a statement on that PostgreSQL.
database() {
  psql_session --command "$1" </dev/null
}

# psql on that PostgreSQL, which runs what its input holds.
psql_session() {
  docker compose --file local-services/compose.yaml exec --no-TTY postgres \
    psql --username=provatia --dbname=postgres --quiet --tuples-only "$@"
}

# The programs that the suites run beside a kernel, which one command builds:
# Cargo compiles a crate again for a program that asks for other features.
# shellcheck disable=SC2034 # The scripts that source this file build them.
PROGRAMS=(--package provatia-lti-tool --package provatia-platform
  --package provatia-test-cat-engine --package provatia-test-learning-platform
  --package provatia-programmes --package provatia-runtime-adapter)

# Whether the test CAT engine has printed its URL to the file $1, or ended.
engine_printed() {
  [[ -s $1 ]] || ! kill -0 "$engine_pid" 2>/dev/null
}

# Starts the test CAT engine of this run on a port the system assigns, sets
# engine_pid, and exports the base URL the engine prints once it listens as
# PROVATIA_TEST_CAT_ENGINE_URL, at which the suites reach it.
start_engine() {
  local printed line
  printed=$(mktemp)
  target/debug/provatia-test-cat-engine --listen 127.0.0.1:0 >"$printed" &
  engine_pid=$!
  wait_for 60 engine_printed "$printed"
  line=$(head -n 1 "$printed")
  rm "$printed"
  if [[ $line != "engine URL: "* ]]; then
    echo "the test CAT engine ended before it printed its URL" >&2
    return 1
  fi
  export PROVATIA_TEST_CAT_ENGINE_URL=${line#engine URL: }
}

# Every suite by its path, the kernel's guide first, since it needs a tenant
# without content, with the minutes it takes on a machine of CI, by which
# scripts/changed-parts.ts shares those a change needs among machines.
SUITES="
scripts/test-kernel-api-guide.ts 1
scripts/test-platform-api-guide.ts 1
packages/kernel-client 1
packages/attempt-controller 1
packages/player-components 1
packages/player 2
packages/candidate-interface 3
packages/staff-interface 15
crates/provatia-kernel-client 1
crates/provatia-lti-tool 1
crates/provatia-platform 9
tools/end-to-end/launch 1
tools/end-to-end/attempts 1
tools/end-to-end/examination 6
tools/end-to-end/simulations 20
"

# Runs the suite $1, stopped well after the longest of its kind ends on CI.
run_suite() {
  case $1 in
    scripts/*) bounded 900 node "$1" ;;
    packages/*) bounded 3600 pnpm --filter "./$1" test-kernel ;;
    crates/*) bounded 1800 cargo test --locked --no-fail-fast --package "${1#crates/}" --test against_kernel ;;
    tools/end-to-end/*)
      bounded 5400 pnpm --filter @provatia/end-to-end exec playwright test \
        --config "${1##*/}" --output "test-results/${1##*/}"
      ;;
  esac
}

# Runs the suites that the arguments name or, without any, every one, each
# also after one that failed, so that one run tells of all; or the arguments
# as a command, when the first names no suite.
run_suites() {
  local failed=0 suite
  if (($# > 0)) && ! grep --quiet "^$1 " <<<"$SUITES"; then
    "$@"
    return
  fi
  while read -r suite _ <&3; do
    if [[ -n $suite && (" $* " == *" $suite "* || $# == 0) ]]; then
      run_suite "$suite" || failed=1
    fi
  done 3<<<"$SUITES"
  return "$failed"
}
