#!/usr/bin/env bash
# Builds and serves a kernel with a tenant, on databases and a port of its
# own, and runs against it every suite that needs one, those named, those of a
# directory named, or the command given. It needs the local services and what
# `pnpm build` writes.
#
# Usage: scripts/test-with-kernel.sh [suite of SUITES ... | command ...], such as
#   scripts/test-with-kernel.sh packages/player tools/end-to-end/simulations
#   scripts/test-with-kernel.sh pnpm --filter @provatia/player test-screen-reader
# `--shares` prints the suites that each machine of CI runs, as JSON.
set -euo pipefail
cd "$(dirname "$0")/.."
# shellcheck source=SCRIPTDIR/lib/services.sh
source scripts/lib/services.sh

# Every suite by its path, the kernel's guide first, since it needs a tenant
# without content. A line holds what one machine of CI runs, 9 to 12 minutes.
# The suite of the reference simulations is cut by their testing programmes:
# those also taken in Firefox and WebKit stand beside `launch`, which needs
# these browsers too. Playwright cuts that of the staff interface, in four.
SUITES="
scripts/test-kernel-api-guide.ts scripts/test-platform-api-guide.ts packages/kernel-client packages/player tools/end-to-end/attempts tools/end-to-end/examination packages/staff-interface/2-of-4
crates/provatia-platform packages/staff-interface/4-of-4
packages/staff-interface/1-of-4 packages/staff-interface/3-of-4
tools/end-to-end/launch tools/end-to-end/simulations/pte-academic,tka-sd-smp,ielts-academic,toefl-itp,toefl-ibt,skd-cpns,tka,eps-topik,utbk-snbt,jft-basic,jlpt packages/attempt-controller crates/provatia-kernel-client
tools/end-to-end/simulations/tbs-lpdp,ukbi-adaptif,toeic,seleksi-kedinasan,ielts-general-training,ielts-for-ukvi,skb-cpns,pppk,simak-ui packages/candidate-interface packages/player-components crates/provatia-lti-tool
"
if [ "${1:-}" = --shares ]; then
  jq --null-input --raw-input --compact-output '[inputs | select(. != "")]' <<<"$SUITES"
  exit
fi

# Runs the suite $1, stopped well after the longest of its kind ends on CI.
run_suite() {
  local suite programmes cut
  case $1 in
    scripts/*) bounded 900 node "$1" ;;
    packages/*/*)
      cut=${1##*/}
      bounded 3600 pnpm --filter "./${1%/*}" test-kernel --shard "${cut/-of-//}" --output "test-results/$cut"
      ;;
    packages/*) bounded 3600 pnpm --filter "./$1" test-kernel ;;
    crates/*) bounded 1800 cargo test --locked --no-fail-fast --package "${1#crates/}" --test against_kernel ;;
    tools/end-to-end/*)
      IFS=/ read -r suite programmes <<<"${1#tools/end-to-end/}"
      bounded 5400 pnpm --filter @provatia/end-to-end exec playwright test \
        --config "$suite" --output "test-results/${1##*/}" ${programmes:+"programmes/(${programmes//,/|})\.spec"}
      ;;
  esac
}

# The suites of this run that failed, each after a space.
failed=
# Runs the suites that the arguments name, themselves or their directory, or,
# without any, every one, each also after one that failed, so that one run
# tells of all; or the arguments as a command, when the first names no suite.
run_suites() {
  local suite named
  if (($# > 0)) && [[ " ${SUITES//$'\n'/ } " != *" $1"[\ /]* ]]; then
    "$@"
    return
  fi
  named=$(IFS='|' && echo "$*")
  for suite in $SUITES; do
    if (($# == 0)) || [[ $suite/ =~ ^($named)/ ]]; then
      run_suite "$suite" || failed+=" $suite"
    fi
  done
  [ -z "$failed" ]
}

# The services with a database of their own in this run, each owned by a role
# named as the database is.
SERVICES=(kernel lti platform)
server=postgres://provatia:provatia@127.0.0.1:5433
run=provatia_run_$(secret | cut -c 1-16)
owner_password=$(secret)
database_url() {
  echo "postgres://${run}_$1:$owner_password@${server#*@}/${run}_$1"
}
superuser_url() {
  echo "$server/${run}_$1"
}

port=$(free_port)
work=$(mktemp -d)
mkdir "$work/objects"
export PROVATIA_URL=http://127.0.0.1:$port
export PROVATIA_TEST_DATABASE_URL=$server/postgres
PROVATIA_LTI_DATABASE_URL=$(database_url lti)
PROVATIA_PLATFORM_DATABASE_URL=$(database_url platform)
export PROVATIA_LTI_DATABASE_URL PROVATIA_PLATFORM_DATABASE_URL

# The kernel, which alone is told where its database and its objects are: the
# suites, and the services they start, have its HTTP API, and this program,
# which runs a command of it as its operator does.
export PROVATIA_KERNEL_COMMAND=$work/kernel
cat >"$PROVATIA_KERNEL_COMMAND" <<SH
#!/bin/sh
exec env "PROVATIA_DATABASE_URL=$(database_url kernel)" "PROVATIA_OBJECT_STORE_URL=file://$work/objects" \\
  "PROVATIA_LISTEN_ADDRESS=127.0.0.1:$port" PROVATIA_ALLOW_INSECURE_CAT_ENGINES=true \\
  "PROVATIA_CAT_CREDENTIAL_KEY=$(sealing_key)" "$PWD/target/debug/provatia-kernel" "\$@"
SH
chmod +x "$PROVATIA_KERNEL_COMMAND"

# psql on that PostgreSQL, which runs what its input holds.
psql_session() {
  docker compose --file local-services/compose.yaml exec --no-TTY postgres \
    psql --username=provatia --dbname=postgres --quiet --tuples-only "$@"
}

# Migrates the database of each service by the URL that the command $1 prints
# of it.
migrate() {
  PROVATIA_DATABASE_URL=$("$1" kernel) target/debug/provatia-kernel migrate >/dev/null
  PROVATIA_LTI_DATABASE_URL=$("$1" lti) target/debug/provatia-lti-tool migrate >/dev/null
  PROVATIA_PLATFORM_DATABASE_URL=$("$1" platform) target/debug/provatia-platform migrate >/dev/null
}

# Creates the database of each service, with an owner who is no superuser and
# closed to every other role, as an installation has it (docs/installing.md,
# "On one machine"): the services of every suite do without those rights. The
# services' roles belong to the whole server, and only who creates one, or is
# granted it as PostgreSQL grants it to that user, may grant it. So a superuser
# migrates each database first, after which the server has every role, whoever
# else creates them at the same time, and grants them to the owner. What the
# runs that were killed left is removed in the background. A session of psql
# holds an advisory lock on the run's name until this script, and what it
# started, has ended, however it ends: a run whose lock is free has ended.
create_databases() {
  local service
  exec 8> >(psql_session >"$work/locked")
  cat >&8 <<SQL
SELECT 'locked' FROM pg_advisory_lock(hashtextextended('$run', 0));
SELECT format('DROP DATABASE IF EXISTS %I WITH (FORCE)', datname) FROM pg_database
WHERE datname ~ '^provatia_run_[0-9a-f]{16}_' AND datname NOT LIKE '$run%'
  AND pg_try_advisory_lock(hashtextextended(substring(datname FROM '^provatia_run_[0-9a-f]{16}'), 0)) \\gexec
SELECT format('DROP ROLE IF EXISTS %I', rolname) FROM pg_roles
WHERE rolname ~ '^provatia_run_[0-9a-f]{16}_' AND rolname NOT LIKE '$run%'
  AND pg_try_advisory_lock(hashtextextended(substring(rolname FROM '^provatia_run_[0-9a-f]{16}'), 0)) \\gexec
SQL
  wait_for 60 test -s "$work/locked"
  printf 'CREATE DATABASE %s;\n' "${SERVICES[@]/#/${run}_}" | psql_session --set=ON_ERROR_STOP=1
  migrate superuser_url
  for service in "${SERVICES[@]}"; do
    psql_session --set=ON_ERROR_STOP=1 <<SQL
DROP DATABASE ${run}_$service WITH (FORCE);
CREATE ROLE ${run}_$service LOGIN CREATEROLE PASSWORD '$owner_password';
SELECT format('GRANT %I TO ${run}_$service WITH ADMIN TRUE, INHERIT FALSE, SET FALSE', rolname) FROM pg_roles
WHERE rolname LIKE 'provatia\\_%' AND NOT rolcanlogin \\gexec
CREATE DATABASE ${run}_$service OWNER ${run}_$service;
REVOKE ALL ON DATABASE ${run}_$service FROM PUBLIC;
SQL
  done
  migrate database_url
}

# The kernel's log is in the run's directory, which this removes: a run that
# fails prints the log's last lines first, and then which suites failed.
cleanup() {
  local status=$? service
  if ((status != 0)) && [ -s "$work/kernel.log" ]; then
    echo "the last lines of the kernel's log:" >&2
    tail -n 50 "$work/kernel.log" >&2
  fi
  [ -z "$failed" ] || echo "failed:$failed" >&2
  stop_started
  for service in "${SERVICES[@]}"; do
    echo "DROP DATABASE IF EXISTS ${run}_$service WITH (FORCE);"
    echo "DROP ROLE IF EXISTS ${run}_$service;"
  done | psql_session || true
  rm -rf "$work"
}
trap cleanup EXIT

# One command builds every program that the suites run: Cargo compiles a crate
# again for a program that asks for other features.
cargo build --locked --package provatia-kernel --package provatia-lti-tool --package provatia-platform \
  --package provatia-test-cat-engine --package provatia-test-learning-platform --package provatia-programmes
create_databases
tenant=$("$PROVATIA_KERNEL_COMMAND" tenant create --name "Example School")
PROVATIA_CREDENTIAL=$("$PROVATIA_KERNEL_COMMAND" credential issue --tenant "$tenant" "${SCOPES[@]/#/--scope=}")
"$PROVATIA_KERNEL_COMMAND" serve >"$work/kernel.log" &
target/debug/provatia-test-cat-engine --listen 127.0.0.1:0 >"$work/engine" &
wait_for 60 probe --fail "$PROVATIA_URL/health/ready"
wait_for 60 grep --quiet "^engine URL: " "$work/engine"
PROVATIA_TEST_CAT_ENGINE_URL=$(sed -n 's/^engine URL: //p' "$work/engine")
export PROVATIA_CREDENTIAL PROVATIA_TEST_CAT_ENGINE_URL
run_suites "$@"
