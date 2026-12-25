#!/usr/bin/env bash
# Installs the kernel, the LTI tool, and the assessment platform from their
# release images on one machine, as an operator does, and tries what such an
# installation promises. The end of the file lists the steps, each of which
# goes on with what those before it left. docs/installing.md states what it
# needs.
set -euo pipefail
cd "$(dirname "$0")/../.."
# shellcheck source=SCRIPTDIR/../../scripts/lib/services.sh
source scripts/lib/services.sh

# The bound of each command of Docker but the images' build.
COMMAND_SECONDS=120
# The bound of the administrator's first sign-in, which waits up to 10 s for
# the authenticator's next time step, and of the examination they publish.
ADMINISTRATOR_SECONDS=120
# Its candidates: more than start while the installation is backed up.
CANDIDATES=600
# The bound of a block of the guide's commands, whose longest wait, for the
# kernel of an upgrade, is of 30 s.
BLOCK_SECONDS=300

work=$(mktemp -d)
root=$PWD
learning_platform_pid=
candidates_pid=
earlier_images=()
standbys=()
PROVATIA_POSTGRES_PASSWORD=$(secret)
PROVATIA_KERNEL_DATABASE_PASSWORD=$(secret)
PROVATIA_LTI_DATABASE_PASSWORD=$(secret)
PROVATIA_PLATFORM_DATABASE_PASSWORD=$(secret)
PROVATIA_LTI_SECRET_KEY=$(sealing_key)
PROVATIA_PLATFORM_SECRET_KEY=$(sealing_key)
PROVATIA_POSTGRES_PORT=$(free_port)
PROVATIA_KERNEL_PORT=$(free_port)
PROVATIA_LTI_PORT=$(free_port)
PROVATIA_PLATFORM_PORT=$(free_port)
PROVATIA_DOMAIN=provatia.test
PROVATIA_CERTIFICATE_DIRECTORY=$work/certificates
PROVATIA_HTTPS_PORT=$(free_port)
PROVATIA_HTTP_PORT=$(free_port)
PROVATIA_KERNEL_PUBLIC_URL=http://127.0.0.1:$PROVATIA_KERNEL_PORT
PROVATIA_LTI_PUBLIC_URL=http://127.0.0.1:$PROVATIA_LTI_PORT/
PROVATIA_PLATFORM_PUBLIC_URL=http://127.0.0.1:$PROVATIA_PLATFORM_PORT/
export PROVATIA_POSTGRES_PASSWORD PROVATIA_KERNEL_DATABASE_PASSWORD PROVATIA_LTI_DATABASE_PASSWORD \
  PROVATIA_PLATFORM_DATABASE_PASSWORD PROVATIA_LTI_SECRET_KEY PROVATIA_PLATFORM_SECRET_KEY \
  PROVATIA_POSTGRES_PORT PROVATIA_KERNEL_PORT PROVATIA_LTI_PORT PROVATIA_PLATFORM_PORT PROVATIA_DOMAIN \
  PROVATIA_CERTIFICATE_DIRECTORY PROVATIA_HTTPS_PORT PROVATIA_HTTP_PORT PROVATIA_KERNEL_PUBLIC_URL \
  PROVATIA_LTI_PUBLIC_URL PROVATIA_PLATFORM_PUBLIC_URL
kernel=$PROVATIA_KERNEL_PUBLIC_URL
tool=$PROVATIA_LTI_PUBLIC_URL
platform=$PROVATIA_PLATFORM_PUBLIC_URL
certificate=$PROVATIA_CERTIFICATE_DIRECTORY/fullchain.pem

installation() {
  docker compose --file "$root/installation/compose.yaml" --file "$root/installation/compose.host-network.yaml" \
    --project-name "provatia-installation-test-$$" "$@"
}
published() {
  docker compose --file "$root/installation/compose.yaml" --file "$root/installation/compose.proxy.yaml" \
    --project-name "provatia-installation-test-$$" "$@"
}
cleanup() {
  local status=$?
  if ((status != 0)); then
    published logs --no-color --tail 20 >&2 || true
  fi
  if ((${#standbys[@]} != 0)); then
    docker rm --force --volumes "${standbys[@]}" >/dev/null 2>&1 || true
  fi
  published down --volumes --rmi local >/dev/null 2>&1 || true
  if ((${#earlier_images[@]} != 0)); then
    docker image rm --force "${earlier_images[@]}" >/dev/null 2>&1 || true
  fi
  for pid in $learning_platform_pid $candidates_pid; do
    kill -KILL "$pid" 2>/dev/null || true
    wait "$pid" 2>/dev/null || true
  done
  rm -rf "$work"
}
trap cleanup EXIT

fail() {
  echo "$1" >&2
  exit 1
}

# Runs a command of a service's image, after the options of `run`, if any.
run_image() {
  bounded "$COMMAND_SECONDS" installation run --rm --no-deps "$@"
}

image_of() {
  echo "provatia-installation-test-$$-$1"
}

# A request through the proxy to the service of the first argument.
through_proxy() {
  local service=$1 path=$2
  shift 2
  curl --silent --connect-timeout 10 --max-time 30 --cacert "$certificate" \
    --connect-to "::127.0.0.1:$PROVATIA_HTTPS_PORT" "$@" "https://$service.$PROVATIA_DOMAIN$path"
}

# Waits until each service named is ready behind the proxy.
wait_behind_proxy() {
  local name
  for name in "$@"; do
    wait_for 60 through_proxy "$name" /health/ready --fail
  done
}

# Starts candidates who answer through the proxy until they are stopped, with
# the arguments as the last of installation/test/answering-candidates.ts.
start_candidates() {
  rm -f "$work/candidates"
  PROVATIA_CREDENTIAL=$credential node installation/test/answering-candidates.ts "$PROVATIA_HTTPS_PORT" \
    "$PROVATIA_DOMAIN" "$certificate" "$delivery" "$@" </dev/null >"$work/candidates" &
  candidates_pid=$!
  wait_for 60 test -s "$work/candidates"
}

# Stops the candidates, and fails with the argument when one of them did.
stop_candidates() {
  kill -TERM "$candidates_pid"
  wait "$candidates_pid" || fail "$1"
  candidates_pid=
  tail -n 1 "$work/candidates"
}

# Prints the commands of a shell block of the operator's guide, which is
# docs/installing.md and docs/operating.md: the second argument is its number
# under the heading of the first.
commands_of() {
  awk -v heading="$1" -v block="$2" '
    /^#+ / { here = $0 == heading }
    /^ *```$/ { inside = 0 }
    here && inside && count == block { print; found = 1 }
    here && /^ *```sh$/ { inside = 1; count++ }
    END { if (!found) { print "the guide gives no block " block " of " heading > "/dev/stderr"; exit 1 } }
  ' "$root/docs/installing.md" "$root/docs/operating.md"
}

# Runs the commands of a shell block of the guide, given by its heading and
# its number, in the test's own directory, to which their files go.
follow() (
  commands=$(commands_of "$1" "$2") || exit 1
  cd "$work"
  eval "$commands"
)

# The kernel is ready, and lists the content of a tenant whose API credential
# its image issued.
#
# services/operations#Kernel run from its image
install_services() {
  local tenant listed
  # The variables that Dockerfile takes, when they are set, say how it compiles.
  bounded 3600 installation build --quiet --build-arg CARGO_PROFILE_RELEASE_LTO \
    --build-arg CARGO_PROFILE_RELEASE_CODEGEN_UNITS --build-arg CARGO_PROFILE_RELEASE_OPT_LEVEL \
    kernel lti-tool platform </dev/null
  bounded "$BLOCK_SECONDS" follow "## On one machine" 5 </dev/null
  wait_for 60 probe --fail "$kernel/health/ready"

  tenant=$(run_image kernel tenant create --name "Example School" </dev/null)
  credential=$(run_image kernel credential issue --tenant "$tenant" "${SCOPES[@]/#/--scope=}" </dev/null)
  listed=$(api --header "Authorization: Bearer $credential" "$kernel/v1/content")
  [ "$(jq '.data | length' <<<"$listed")" = 0 ] || fail "a new tenant's content is not empty: $listed"
  delivery=$(deliver_package content/planets "$kernel" "$credential" "$work" test.xml)
}

# A learner's launch from the test learning platform shows the player, whose
# bundle and stylesheets the tool serves.
#
# services/operations#LTI tool run from its image
launch_learner() {
  local issuer form player file
  cargo build --locked --package provatia-test-learning-platform
  target/debug/provatia-test-learning-platform --listen 127.0.0.1:0 --client-id provatia-tool \
    --deployment-id deployment-1 --login-url "${tool}login" --launch-url "${tool}launch" \
    --key-set-url "${tool}jwks" >"$work/learning-platform" &
  learning_platform_pid=$!
  wait_for 30 grep --quiet '^token URL' "$work/learning-platform"
  issuer=$(sed -n 's/^issuer: //p' "$work/learning-platform")
  run_image --interactive lti-tool platform register --issuer "$issuer" --client-id provatia-tool \
    --deployment-id deployment-1 --key-set-url "$issuer/jwks" --authorization-url "$issuer/authorize" \
    --token-url "$issuer/token" <<<"$credential"
  run_image lti-tool link bind --issuer "$issuer" --deployment-id deployment-1 --resource-link-id link-1 \
    --delivery-id "$delivery" </dev/null
  wait_for 60 probe --fail "${tool}configuration"

  # As a browser makes it: the redirects to the learning platform's form, and
  # the form's post with the tool's cookie.
  form=$(api --location --cookie-jar "$work/cookies" \
    "$issuer/launch?user=learner-1&link=link-1&role=Learner&line_item=false&anonymous=false")
  field() {
    sed -n "s/.*name=\"$1\" value=\"\([^\"]*\)\".*/\1/p" <<<"$form"
  }
  player=$(api --cookie "$work/cookies" --data-urlencode "id_token=$(field id_token)" \
    --data-urlencode "state=$(field state)" "${tool}launch")
  grep --quiet '<provatia-player ' <<<"$player" || fail "the launch shows no player: $player"
  for file in player/provatia-player.js player/tokens.css pages.css; do
    api --output /dev/null "$tool$file"
  done
}

# The administrator of the first organisation opens their invitation link at
# the platform's address, signs in to the staff interface, and publishes an
# examination.
#
# services/operations#Assessment platform run from its image
sign_administrator_in() {
  local invitation
  invitation=$(bounded "$BLOCK_SECONDS" follow "### The first organisation" 1 </dev/null)
  wait_for 60 probe --fail "${platform}health/ready"
  bounded "$ADMINISTRATOR_SECONDS" node installation/test/administrator.ts "$invitation" rina@example.org \
    "$CANDIDATES" </dev/null >"$work/administrator"
  [ "$(head -n 1 "$work/administrator")" = "Rina Halim" ] ||
    fail "the administrator signed in as no staff member of theirs: $(head -n 1 "$work/administrator")"
  tail -n +2 "$work/administrator" >"$work/access-codes"
}

# While candidates start their examination, the commands of the guide back the
# installation up. They restore it once everything it held is deleted, and
# each candidate goes on.
#
# services/operations#Installation backed up during an examination
restore_backup() {
  node installation/test/examination-candidates.ts "$platform" start <"$work/access-codes" >"$work/started" &
  candidates_pid=$!
  wait_for 60 test -s "$work/started"
  bounded "$BLOCK_SECONDS" follow "## Backup" 1 </dev/null
  kill -TERM "$candidates_pid"
  wait "$candidates_pid" || fail "a candidate did not start while the installation was backed up"
  candidates_pid=
  tail -n 1 "$work/started"

  bounded "$COMMAND_SECONDS" installation down --volumes </dev/null
  bounded "$BLOCK_SECONDS" follow "## Backup" 2 </dev/null
  bounded "$COMMAND_SECONDS" installation up --detach </dev/null
  wait_for 60 probe --fail "$kernel/health/ready"
  wait_for 60 probe --fail "${platform}health/ready"
  bounded "$COMMAND_SECONDS" node installation/test/examination-candidates.ts "$platform" finish <"$work/access-codes"
}

# The kernel, told to stop, answers an import whose archive's last byte is
# sent 15 s after the rest, past the 10 s that Docker grants by default.
#
# services/operations#Termination during a save
stop_during_import() {
  local archive=$work/planets.zip size import_pid containers container status
  size=$(wc -c <"$archive")
  {
    head -c "$((size - 1))" "$archive"
    sleep 15
    tail -c 1 "$archive"
  } | api "$kernel/v1/packages" --header "Authorization: Bearer $credential" \
    --header "Content-Type: application/zip" --upload-file - --request POST --output /dev/null &
  import_pid=$!
  sleep 1
  # The kernel first, since Compose stops what depends on it before it, while
  # the import would go on.
  bounded "$COMMAND_SECONDS" installation stop kernel </dev/null
  bounded "$COMMAND_SECONDS" installation stop lti-tool platform </dev/null
  wait "$import_pid" || fail "the kernel stopped without an answer to the import in progress"
  containers=$(installation ps --all --quiet kernel lti-tool platform </dev/null)
  for container in $containers; do
    status=$(docker inspect --format '{{.State.ExitCode}}' "$container")
    [ "$status" = 0 ] || fail "$(docker inspect --format '{{.Name}}' "$container") stopped with status $status"
  done
}

# The proxy publishes the three over HTTPS, and sends no page, no credential,
# and no launch on that came without it. Docker is told to start again
# whichever container stops by itself, and to bound its log. Inside the
# services' network, the kernel is reached by its public name.
#
# services/operations#Installation left to itself
publish_services() {
  local expected name path status answered containers container
  mkdir "$PROVATIA_CERTIFICATE_DIRECTORY"
  openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -days 1 -subj "/CN=$PROVATIA_DOMAIN" \
    -addext "subjectAltName=DNS:kernel.$PROVATIA_DOMAIN,DNS:lti.$PROVATIA_DOMAIN,DNS:exams.$PROVATIA_DOMAIN" \
    -keyout "$PROVATIA_CERTIFICATE_DIRECTORY/privkey.pem" -out "$certificate" 2>/dev/null
  bounded "$COMMAND_SECONDS" published up --detach </dev/null
  wait_behind_proxy kernel lti exams
  for expected in "kernel /v1/content 403" "lti /launch 403" "exams /v1/me 403" "exams /staff/ 301"; do
    read -r name path status <<<"$expected"
    answered=$(probe --write-out "%{http_code}" --header "Host: $name.$PROVATIA_DOMAIN" \
      "http://127.0.0.1:$PROVATIA_HTTP_PORT$path")
    [ "$answered" = "$status" ] ||
      fail "$name answers http://$name.$PROVATIA_DOMAIN$path with $answered, not $status"
  done
  containers=$(published ps --all --quiet </dev/null)
  for container in $containers; do
    [ "$(docker inspect --format '{{.HostConfig.RestartPolicy.Name}} {{.HostConfig.LogConfig.Type}}' "$container")" = \
      "unless-stopped local" ] ||
      fail "Docker does not start $(docker inspect --format '{{.Name}}' "$container") again, or keeps its whole log"
  done
  bounded "$COMMAND_SECONDS" published exec --no-TTY proxy curl --silent --show-error --fail --output /dev/null \
    --cacert /etc/provatia/certificates/fullchain.pem "https://kernel.$PROVATIA_DOMAIN/health/ready" </dev/null
}

# The proxy bounds what one address asks of each service, and no other
# address has less for it.
#
# platform/operations#Flood of sign-ins
# platform/operations#Staff of one school
exceed_bounds() {
  local answered
  bounded "$COMMAND_SECONDS" node installation/test/proxy-bounds.ts "$PROVATIA_HTTPS_PORT" "$PROVATIA_DOMAIN" "$certificate" </dev/null
  # The address that has just sent more sign-ins than its bound has few left.
  # The proxy's own is another, and has all of its 60.
  answered=$(bounded "$COMMAND_SECONDS" published exec --no-TTY proxy curl --silent --show-error \
    --parallel --parallel-immediate --parallel-max 60 --output /dev/null --write-out '%{http_code}\n' \
    --cacert /etc/provatia/certificates/fullchain.pem --connect-to ::127.0.0.1:8443 \
    --json '{"email_address": "nobody@example.org", "password": "the password of nobody", "code": "000000"}' \
    "https://exams.$PROVATIA_DOMAIN/v1/sign-in?[1-60]" </dev/null)
  # curl writes 000 for a request without an answer. One whose hash waits for
  # its turn too long is answered 503, by the platform and not for its address.
  [ "$(grep --count --invert-match --line-regexp --extended-regexp '429|000' <<<"$answered")" = 60 ] ||
    fail "60 sign-ins at once from another address were answered, by status: $(sort <<<"$answered" | uniq --count)"
}

# Gives the service of the first argument the image of a next release: the one
# it has, with the instructions of a Dockerfile that follow.
release_next() {
  local image container instruction changes=()
  image=$(image_of "$1")
  shift
  for instruction in "$@"; do
    changes+=(--change "$instruction")
  done
  earlier_images+=("$(docker image inspect --format '{{.Id}}' "$image")")
  container=$(docker create "$image")
  docker commit "${changes[@]}" "$container" "$image" >/dev/null
  docker rm "$container" >/dev/null
}

# Fails unless one container of each service runs, of the image that the
# service has now.
runs_newest() {
  local service
  for service in "$@"; do
    [ "$(published ps --quiet "$service" </dev/null | xargs docker inspect --format '{{.Image}}')" = \
      "$(docker image inspect --format '{{.Id}}' "$(image_of "$service")")" ] ||
      fail "the upgrade left $service as it was, or beside the earlier one"
  done
}

# Follows the argument's shell block of "An installation by Compose" on the
# installation that the proxy publishes.
upgrade() (
  # The commands of the guide call it.
  # shellcheck disable=SC2329
  installation() {
    published "$@"
  }
  follow "### An installation by Compose" "$1"
)
REPLACE_KERNEL=2
UPGRADE_OTHERS=3
RESTORE_OTHERS=4

# While candidates answer, the commands of the guide upgrade the installation,
# first to a kernel that does not start and to a platform that does not
# migrate, and bring the earlier LTI tool and platform back.
#
# kernel/operations#Installation by Compose upgraded during an examination
# kernel/operations#New kernel that does not become ready
# platform/operations#Assessment platform stopped for its migration
upgrade_during_examination() {
  local earlier serving service earlier_lti_tool earlier_platform
  start_candidates

  earlier=$(published ps --quiet kernel </dev/null)
  release_next kernel 'CMD ["--version"]'
  if bounded "$BLOCK_SECONDS" upgrade "$REPLACE_KERNEL" </dev/null; then
    fail "the upgrade went on with a kernel that does not start"
  fi
  serving=$(published ps --quiet kernel </dev/null)
  grep --quiet "$earlier" <<<"$serving" || fail "the upgrade stopped the earlier kernel for one that does not start"
  docker rm --force "$(grep --invert-match "$earlier" <<<"$serving")" >/dev/null
  release_next kernel 'CMD ["serve"]'
  bounded "$BLOCK_SECONDS" upgrade "$REPLACE_KERNEL" </dev/null
  runs_newest kernel

  earlier_lti_tool=$(docker image inspect --format '{{.Id}}' "$(image_of lti-tool)")
  earlier_platform=$(docker image inspect --format '{{.Id}}' "$(image_of platform)")
  release_next lti-tool 'CMD ["serve"]'
  release_next platform 'ENTRYPOINT ["/none"]'
  if bounded "$BLOCK_SECONDS" upgrade "$UPGRADE_OTHERS" </dev/null; then
    fail "the upgrade went on with a platform whose migration failed"
  fi
  bounded "$BLOCK_SECONDS" upgrade "$RESTORE_OTHERS" </dev/null
  bounded "$COMMAND_SECONDS" published start lti-tool platform </dev/null
  wait_behind_proxy lti exams
  release_next platform 'ENTRYPOINT ["/usr/local/bin/provatia-platform"]' 'CMD ["serve"]'
  bounded "$BLOCK_SECONDS" upgrade "$UPGRADE_OTHERS" </dev/null
  runs_newest kernel lti-tool platform
  wait_behind_proxy kernel lti exams

  # Back from the new two once they have started. The images of the earlier
  # release get their names again, as a build from its checkout gives them.
  bounded "$COMMAND_SECONDS" published stop lti-tool platform </dev/null
  bounded "$BLOCK_SECONDS" upgrade "$RESTORE_OTHERS" </dev/null
  for service in lti-tool platform; do
    earlier_images+=("$(docker image inspect --format '{{.Id}}' "$(image_of "$service")")")
  done
  docker tag "$earlier_lti_tool" "$(image_of lti-tool)"
  docker tag "$earlier_platform" "$(image_of platform)"
  bounded "$COMMAND_SECONDS" published up --detach --no-deps lti-tool platform </dev/null
  runs_newest lti-tool platform
  wait_behind_proxy lti exams

  stop_candidates "the upgrade interrupted an attempt"
}

# While PostgreSQL does not answer, the proxy passes on the kernel's refusal.
#
# platform/operations#Refusal of a service that cannot reach its database
pause_database() {
  local answered
  bounded "$COMMAND_SECONDS" published pause postgres </dev/null
  answered=$(through_proxy kernel /v1/content --header "Authorization: Bearer $credential" --output /dev/null \
    --write-out '%{http_code} %{content_type}')
  bounded "$COMMAND_SECONDS" published unpause postgres </dev/null
  [ "$answered" = "503 application/problem+json" ] ||
    fail "the proxy passes on the kernel's refusal without its database as $answered"
}

# The container of a server of PostgreSQL: a is the installation's own, and b
# and c, its standbys, run beside it.
server() {
  if [ "$1" = a ]; then
    published ps --all --quiet postgres </dev/null
  else
    echo "provatia-installation-test-$$-standby-$1"
  fi
}

# Runs, as the user postgres on the server of the first argument, the commands
# of a shell block of the guide: the heading and the number that follow.
on_server() {
  local container commands
  container=$(server "$1")
  commands=$(commands_of "$2" "$3") || return 1
  bounded "$COMMAND_SECONDS" docker exec --interactive --env address=postgres --env name="$1" \
    --env password="$PROVATIA_POSTGRES_PASSWORD" "$container" bash -euo pipefail <<<"$commands"
}

# Whether as many standbys as the second argument says follow the first.
is_followed_by() {
  [ "$(docker exec "$(server "$1")" psql --username=postgres --tuples-only --no-align \
    --command="SELECT count(*) FROM pg_stat_replication WHERE state = 'streaming'")" = "$2" ]
}

# While candidates answer, PostgreSQL loses its primary, and then the standby
# left. The commands of docs/operating.md, "Losing a machine", go on with a
# standby, to which the services' name of PostgreSQL moves, and no answer
# acknowledged before is missing.
#
# kernel/operations#Primary lost during an examination
# kernel/operations#Last standby lost during an examination
lose_database_servers() {
  local setting_up="### Setting up the servers" promoting="### Promoting a standby" \
    waiting="### When answers wait for a standby" network="provatia-installation-test-$$_default" \
    name primary=b standby=c
  local -A held=()
  on_server a "$setting_up" 1
  for name in b c; do
    standbys+=("$(server "$name")")
    docker run --detach --name "$(server "$name")" --network "$network" --user postgres --entrypoint sleep \
      "$(docker inspect --format '{{.Config.Image}}' "$(server a)")" infinity >/dev/null
    on_server "$name" "$setting_up" 2
    docker exec "$(server "$name")" bash -c \
      'chmod 700 "$PGDATA" && pg_ctl start --log=/tmp/log --options="-c max_connections=150"' >/dev/null
  done
  wait_for 60 is_followed_by a 2
  for name in a b c; do
    on_server "$name" "$setting_up" 3
  done
  start_candidates away

  docker kill "$(server a)" >/dev/null
  for name in b c; do
    held[$name]=$(on_server "$name" "$promoting" 1)
  done
  if [ "$(docker exec "$(server b)" psql --username=postgres --tuples-only --no-align \
    --command="SELECT '${held[b]}'::pg_lsn < '${held[c]}'")" = t ]; then
    primary=c standby=b
  fi
  on_server "$primary" "$promoting" 2
  docker network disconnect "$network" "$(server "$primary")"
  docker network connect --alias postgres "$network" "$(server "$primary")"
  wait_for 60 is_followed_by "$primary" 1
  wait_behind_proxy kernel lti exams

  docker kill "$(server "$standby")" >/dev/null
  on_server "$primary" "$waiting" 1
  on_server "$primary" "$waiting" 2
  wait_behind_proxy kernel
  stop_candidates "an answer acknowledged before the loss of a server is missing"
}

# While a service is stopped, the proxy shows a page that says so in both
# languages.
stop_services() {
  local name answered expected
  bounded "$COMMAND_SECONDS" published stop kernel lti-tool platform </dev/null
  for name in kernel lti exams; do
    answered=$(through_proxy "$name" / --write-out '%{http_code} %{content_type}')
    # 502 where the address of the stopped service refuses, 504 where nothing
    # answers at it.
    for expected in "Reload it in a minute." "Muat ulang satu menit lagi." "^50[24] text/html$"; do
      grep --quiet "$expected" <<<"$answered" ||
        fail "while $name is stopped, the proxy answers without \"$expected\": $answered"
    done
  done
}

install_services
launch_learner
sign_administrator_in
restore_backup
stop_during_import
publish_services
exceed_bounds
upgrade_during_examination
pause_database
lose_database_servers
stop_services
echo "the installation passed every step"
