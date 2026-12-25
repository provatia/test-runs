#!/usr/bin/env bash
# Installs the kernel from its release image with
# local-services/installation.yaml and installation-public-api.yaml, so that
# its PostgreSQL has no network interface but its loopback one, which the
# script checks, creates a tenant and an API credential through the operator
# endpoints, and runs the suites that need a kernel, every one or those named,
# against that one, which they reach through its HTTP API alone.
# docs/testing.md states what it needs.
#
# player/attempt-controller#Network activity during an attempt
# lti/tool#Requests made by the tool
# platform/organisations#Kernel database unreachable from the assessment platform
# kernel/api-conventions#Attempt started through the Rust client library
# kernel/api-conventions#Refusal reported by the TypeScript client library
set -euo pipefail
cd "$(dirname "$0")/.."
# shellcheck source=SCRIPTDIR/lib/bounds.sh
source scripts/lib/bounds.sh
# shellcheck source=SCRIPTDIR/lib/secret.sh
source scripts/lib/secret.sh
# shellcheck source=SCRIPTDIR/lib/suites.sh
source scripts/lib/suites.sh

# The bound of each command of Docker but the image's build.
COMMAND_SECONDS=120

engine_pid=
PROVATIA_POSTGRES_PASSWORD=$(secret)
PROVATIA_KERNEL_DATABASE_PASSWORD=$(secret)
PROVATIA_LTI_DATABASE_PASSWORD=$(secret)
PROVATIA_PLATFORM_DATABASE_PASSWORD=$(secret)
PROVATIA_LTI_SECRET_KEY=$(sealing_key)
PROVATIA_PLATFORM_SECRET_KEY=$(sealing_key)
PROVATIA_OPERATOR_CREDENTIAL=$(secret)
PROVATIA_CAT_CREDENTIAL_KEY=$(secret)
PROVATIA_KERNEL_PORT=$(free_port)
# The kernel's address on the host, at which the suites reach it. The file
# also hands it to the LTI tool and the assessment platform, which this
# script does not start, and requires it, as it requires their database
# passwords, which its PostgreSQL sets for their roles, and their secret
# keys.
PROVATIA_KERNEL_PUBLIC_URL=http://127.0.0.1:$PROVATIA_KERNEL_PORT
export PROVATIA_POSTGRES_PASSWORD PROVATIA_KERNEL_DATABASE_PASSWORD PROVATIA_LTI_DATABASE_PASSWORD \
  PROVATIA_PLATFORM_DATABASE_PASSWORD PROVATIA_LTI_SECRET_KEY PROVATIA_PLATFORM_SECRET_KEY \
  PROVATIA_OPERATOR_CREDENTIAL \
  PROVATIA_CAT_CREDENTIAL_KEY PROVATIA_KERNEL_PORT PROVATIA_KERNEL_PUBLIC_URL
kernel=$PROVATIA_KERNEL_PUBLIC_URL

installation() {
  docker compose --file local-services/installation.yaml --file local-services/installation-public-api.yaml \
    --project-name "provatia-public-api-test-$$" "$@"
}
cleanup() {
  installation down --volumes --rmi local >/dev/null 2>&1 || true
  if [ -n "$engine_pid" ]; then
    kill "$engine_pid" 2>/dev/null || true
    wait "$engine_pid" 2>/dev/null || true
  fi
  drop_databases lti platform
}
trap cleanup EXIT

cargo build --locked "${PROGRAMS[@]}"
create_databases lti platform
build_images kernel
bounded "$COMMAND_SECONDS" installation up --detach --wait postgres </dev/null
interfaces=$(bounded "$COMMAND_SECONDS" installation exec --no-TTY postgres ls /sys/class/net </dev/null)
if [ "$interfaces" != lo ]; then
  echo "the installation's PostgreSQL has a network interface besides its loopback one: ${interfaces//$'\n'/ }" >&2
  exit 1
fi
bounded "$COMMAND_SECONDS" installation run --rm --no-deps kernel migrate </dev/null
bounded "$COMMAND_SECONDS" installation up --detach --no-deps kernel </dev/null
wait_for 60 probe --fail "$kernel/health/ready"

start_engine

operator=(--header "Authorization: Bearer $PROVATIA_OPERATOR_CREDENTIAL")
tenant=$(api "${operator[@]}" "$kernel/v1/tenants" --json '{"name": "Example School", "database": "main"}' |
  jq --raw-output '.id')
PROVATIA_CREDENTIAL=$(api "${operator[@]}" "$kernel/v1/tenants/$tenant/credentials" \
  --json '{"scopes": ["content:read", "content:write", "deliveries:read", "deliveries:write",
    "attempts:read", "attempts:write", "events:read", "results:read", "results:score"]}' |
  jq --raw-output '.secret')
PROVATIA_URL=$kernel
export PROVATIA_URL PROVATIA_CREDENTIAL

run_suites "$@"
echo "the suites pass against a kernel whose PostgreSQL no address of the host reaches"
