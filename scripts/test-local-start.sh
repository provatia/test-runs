#!/usr/bin/env bash
# Runs the local start, `pnpm serve-local`, as a developer does on a machine
# with the documented prerequisites, and checks that the API answers requests
# made with the API credential it prints, that its delivery of the sample test
# starts an attempt, and that the sample test is delivered again with that
# credential and nothing else; then goes through the sample test in the
# example host page it prints, in Chromium, answers one item, and checks the
# kernel's result of the attempt; and opens the invitation link it prints, to
# find the sample content in the item bank, as the suite local-start of
# tools/end-to-end does both. The kernel, the page, and the assessment
# platform serve on ports free on the host. docs/kernel.md#local-start states
# what it needs.
#
# kernel/operations#First run
set -euo pipefail
cd "$(dirname "$0")/.."
# shellcheck source=SCRIPTDIR/lib/bounds.sh
source scripts/lib/bounds.sh
# shellcheck source=SCRIPTDIR/lib/delivery.sh
source scripts/lib/delivery.sh

# The bound of the local start, which builds the kernel on a clean machine.
START_SECONDS=3600

work=$(mktemp -d)
start_pid=
cleanup() {
  if [ -n "$start_pid" ]; then
    stop_tree "$start_pid"
    wait "$start_pid" 2>/dev/null || true
  fi
  rm -rf "$work"
}
trap cleanup EXIT

: >"$work/printed"
PROVATIA_LISTEN_ADDRESS=127.0.0.1:$(free_port) PROVATIA_PAGE_PORT=$(free_port) \
  PROVATIA_PLATFORM_LISTEN_ADDRESS=127.0.0.1:$(free_port) pnpm --silent serve-local >"$work/printed" </dev/null &
start_pid=$!
# Whether the local start has printed where its logs are, the last of what
# it prints; a start that ended before it fails the check at once.
started() {
  if grep --quiet '^logs: ' "$work/printed"; then
    return 0
  fi
  if ! kill -0 "$start_pid" 2>/dev/null; then
    echo "the local start ended before it printed where its logs are" >&2
    exit 1
  fi
  return 1
}
wait_for "$START_SECONDS" started
kernel=$(sed -n 's/^kernel: //p' "$work/printed")
credential=$(sed -n 's/^API credential: //p' "$work/printed")
delivery=$(sed -n 's/^delivery of the sample test: //p' "$work/printed")
page=$(sed -n 's/^example host page: //p' "$work/printed")
administrator=$(sed -n "s/^administrator's email address: //p" "$work/printed")
invitation=$(sed -n "s/^administrator's invitation link: //p" "$work/printed")

state=$(api --header "Authorization: Bearer $credential" "$kernel/v1/deliveries/$delivery" | jq --raw-output '.state')
if [ "$state" != open ]; then
  echo "the delivery of the sample test is $state, not open" >&2
  exit 1
fi
api --header "Authorization: Bearer $credential" "$kernel/v1/deliveries/$delivery/attempts" \
  --json '{ "candidate": "candidate-first-run" }' --output /dev/null
deliver_package content/sample "$kernel" "$credential" "$work" test.xml >/dev/null
echo "the local start's API credential delivers the sample test, whose delivery starts an attempt"
PROVATIA_URL=$kernel PROVATIA_CREDENTIAL=$credential PROVATIA_PAGE_URL=$page \
  PROVATIA_ADMINISTRATOR=$administrator PROVATIA_INVITATION_LINK=$invitation \
  pnpm --silent --filter @provatia/end-to-end test-local-start
