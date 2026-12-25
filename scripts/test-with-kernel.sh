#!/usr/bin/env bash
# Builds and serves a kernel with a tenant, on databases and a port of its
# own, and runs against it every suite that needs one, those named, or the
# command given. It needs the local services and what `pnpm build` writes.
#
# Usage: scripts/test-with-kernel.sh [suite of scripts/lib/suites.sh ... | command ...], such as
#   scripts/test-with-kernel.sh packages/player tools/end-to-end/launch
#   scripts/test-with-kernel.sh pnpm --filter @provatia/player test-screen-reader
set -euo pipefail
cd "$(dirname "$0")/.."
# shellcheck source=SCRIPTDIR/lib/bounds.sh
source scripts/lib/bounds.sh
# shellcheck source=SCRIPTDIR/lib/secret.sh
source scripts/lib/secret.sh
# shellcheck source=SCRIPTDIR/lib/suites.sh
source scripts/lib/suites.sh

port=$(free_port)
work=$(mktemp -d)
mkdir "$work/objects"
PROVATIA_DATABASE_URL=$(database_url kernel)
export PROVATIA_DATABASE_URL
export PROVATIA_OBJECT_STORE_URL=file://$work/objects
export PROVATIA_LISTEN_ADDRESS=127.0.0.1:$port
export PROVATIA_URL=http://127.0.0.1:$port
export PROVATIA_ALLOW_INSECURE_CAT_ENGINES=true
PROVATIA_CAT_CREDENTIAL_KEY=$(secret)
PROVATIA_OPERATOR_CREDENTIAL=$(secret)
export PROVATIA_CAT_CREDENTIAL_KEY PROVATIA_OPERATOR_CREDENTIAL

kernel_pid=
engine_pid=
# The kernel's log is in the run's directory, which this removes: a run that
# fails prints the log's last lines first.
cleanup() {
  local status=$? pid
  if ((status != 0)) && [[ -s $work/kernel.log ]]; then
    echo "the last lines of the kernel's log:" >&2
    tail -n 50 "$work/kernel.log" >&2
  fi
  for pid in $kernel_pid $engine_pid; do
    kill "$pid" 2>/dev/null || true
    wait "$pid" 2>/dev/null || true
  done
  drop_databases kernel lti platform
  rm -rf "$work"
}
trap cleanup EXIT

cargo build --locked --package provatia-kernel "${PROGRAMS[@]}"
create_databases kernel lti platform
target/debug/provatia-kernel migrate >/dev/null
tenant=$(target/debug/provatia-kernel tenant create --name "Example School")
PROVATIA_CREDENTIAL=$(target/debug/provatia-kernel credential issue --tenant "$tenant" --scope content:read \
  --scope content:write --scope deliveries:read --scope deliveries:write --scope attempts:read \
  --scope attempts:write --scope events:read --scope results:read --scope results:score)
export PROVATIA_CREDENTIAL
target/debug/provatia-kernel serve >"$work/kernel.log" &
kernel_pid=$!
wait_for 60 probe --fail "$PROVATIA_URL/health/ready"
start_engine
run_suites "$@"
