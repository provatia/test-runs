#!/usr/bin/env bash
# Starts a local installation: the local services; the kernel serving a
# tenant whose API credential it prints, with a delivery of the sample test
# of content/sample/, which covers every standard interaction; the player's
# example page, which runs an attempt of the sample test in the complete
# player; and the assessment platform, with an organisation bound to the
# tenant and its first administrator, whose invitation link it prints. The
# three serve until interrupted. The logs of the kernel and of the assessment
# platform are in target/, each named by its service and port, so that a start
# beside another keeps its own. README.md, "Run the whole system locally",
# states what it needs.
set -euo pipefail
cd "$(dirname "$0")/.."
# shellcheck source=SCRIPTDIR/lib/services.sh
source scripts/lib/services.sh

# A variable already set keeps its value, so that another database, object
# store, address, or port can be named. The secret key, the bytes 0 to 31,
# is the same in every run, since the database records the first it is given.
# The bucket is kept and deleted with the database, which names its objects.
: "${PROVATIA_DATABASE_URL:=postgres://provatia:provatia@127.0.0.1:5433/provatia_kernel}"
: "${PROVATIA_OBJECT_STORE_URL:=s3://provatia-kernel}"
: "${PROVATIA_S3_ENDPOINT:=http://127.0.0.1:8334}"
: "${PROVATIA_S3_ACCESS_KEY_ID:=provatia}"
: "${PROVATIA_S3_SECRET_ACCESS_KEY:=provatia}"
: "${PROVATIA_LISTEN_ADDRESS:=127.0.0.1:8080}"
: "${PROVATIA_PAGE_PORT:=8081}"
: "${PROVATIA_PLATFORM_DATABASE_URL:=postgres://provatia:provatia@127.0.0.1:5433/provatia_platform}"
: "${PROVATIA_PLATFORM_SECRET_KEY:=AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8=}"
: "${PROVATIA_PLATFORM_LISTEN_ADDRESS:=127.0.0.1:8082}"
kernel=http://$PROVATIA_LISTEN_ADDRESS
page=http://127.0.0.1:$PROVATIA_PAGE_PORT/
platform=http://$PROVATIA_PLATFORM_LISTEN_ADDRESS/
: "${PROVATIA_PLATFORM_PUBLIC_URL:=$platform}"
export PROVATIA_DATABASE_URL PROVATIA_OBJECT_STORE_URL PROVATIA_LISTEN_ADDRESS
export PROVATIA_S3_ENDPOINT PROVATIA_S3_ACCESS_KEY_ID PROVATIA_S3_SECRET_ACCESS_KEY
export PROVATIA_PLATFORM_DATABASE_URL PROVATIA_PLATFORM_SECRET_KEY PROVATIA_PLATFORM_LISTEN_ADDRESS
export PROVATIA_PLATFORM_KERNEL_URL=$kernel PROVATIA_PLATFORM_PUBLIC_URL
export PROVATIA_PLATFORM_STAFF_INTERFACE_DIRECTORY=$PWD/packages/staff-interface/dist
export PROVATIA_PLATFORM_CANDIDATE_INTERFACE_DIRECTORY=$PWD/packages/candidate-interface/dist
export PROVATIA_PLATFORM_FONT_DIRECTORY=$PWD/crates/provatia-platform/fonts/fetched

for address in "$kernel" "$page" "$platform"; do
  if probe "$address"; then
    echo "$address is taken, by another local start or another service: the variables at the head of $0 name other ports" >&2
    exit 1
  fi
done
# Removed here and only appended to below, where one of two starts begun at the
# same moment finds that the other has taken its port.
kernel_log=target/provatia-kernel-${PROVATIA_LISTEN_ADDRESS##*:}.log
platform_log=target/provatia-platform-${PROVATIA_PLATFORM_LISTEN_ADDRESS##*:}.log
rm -f "$kernel_log" "$platform_log"

work=$(mktemp -d)
cleanup() {
  stop_started
  rm -rf "$work"
}
trap cleanup EXIT

# The services are started as a convenience beside the local start, which
# leaves those already running as they are: started from another checkout,
# their bind mounts name other paths, and compose would recreate them under
# the runs that use them. A change of compose.yaml reaches them by the
# start of local-services/README.md.
docker compose --file local-services/compose.yaml up --detach --wait --no-recreate
for url in "$PROVATIA_DATABASE_URL" "$PROVATIA_PLATFORM_DATABASE_URL"; do
  if [[ $url == *@127.0.0.1:5433/* ]]; then
    docker compose --file local-services/compose.yaml exec --no-TTY postgres \
      psql --username=provatia --dbname=postgres --quiet --set=database="${url##*/}" <<'SQL'
SELECT format('CREATE DATABASE %I', :'database')
WHERE NOT EXISTS (SELECT FROM pg_database WHERE datname = :'database')
\gexec
SQL
  fi
done
if [[ $PROVATIA_S3_ENDPOINT == http://127.0.0.1:8334 && $PROVATIA_OBJECT_STORE_URL == s3://* ]]; then
  # Refused where the bucket is there.
  probe --request PUT "$PROVATIA_S3_ENDPOINT/${PROVATIA_OBJECT_STORE_URL#s3://}"
fi
# The first compilation says nothing for minutes.
echo "building the kernel and the assessment platform, which takes some minutes the first time" >&2
cargo build --quiet --locked --package provatia-kernel --package provatia-platform
crates/provatia-platform/fonts/fetch-fonts.sh >/dev/null
pnpm --silent install --frozen-lockfile
echo "building the staff interface and the candidate interface" >&2
pnpm --silent --filter "@provatia/staff-interface..." --filter "@provatia/candidate-interface..." build >/dev/null
target/debug/provatia-kernel migrate >/dev/null
target/debug/provatia-platform migrate >/dev/null
tenant=$(target/debug/provatia-kernel tenant create --name "Sample School")
credential=$(target/debug/provatia-kernel credential issue --tenant "$tenant" "${SCOPES[@]/#/--scope=}")
target/debug/provatia-kernel serve >>"$kernel_log" &
kernel_pid=$!
node packages/player/scripts/serve-page.ts packages/player/example/index.html "$PROVATIA_PAGE_PORT" >/dev/null &
wait_for 60 probe --fail "$kernel/health/ready"
wait_for 60 probe --fail "$page"

delivery=$(deliver_package content/sample "$kernel" "$credential" "$work" test.xml)
token=$(api --header "Authorization: Bearer $credential" "$kernel/v1/deliveries/$delivery/attempts" \
  --json '{ "candidate": "candidate-sample" }' | jq --raw-output '.candidate_session_token.token')
query=$(jq --null-input --raw-output --arg base "$kernel" --arg token "$token" \
  '"base=\($base | @uri)&token=\($token | @uri)"')

organization=$(target/debug/provatia-platform organization create --name "Sample School" <<<"$credential")
# An email address belongs to one staff member of the installation, and the
# database keeps those of earlier runs.
administrator=administrator-$(secret | cut -c 1-8)@example.org
invitation=$(target/debug/provatia-platform staff create-administrator --organization "$organization" \
  --email-address "$administrator" --display-name "Sample Administrator")
target/debug/provatia-platform serve >>"$platform_log" &
wait_for 60 probe --fail "${platform}health/ready"

cat <<EOF
kernel: $kernel
API credential: $credential
delivery of the sample test: $delivery
example host page: $page?$query
staff interface: $platform (not in Safari, which keeps no sign-in over plain HTTP)
administrator's email address: $administrator
administrator's invitation link: $invitation
logs: $kernel_log, $platform_log
EOF
wait "$kernel_pid"
