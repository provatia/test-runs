#!/usr/bin/env bash
# Installs the kernel, the LTI tool, and the assessment platform from their
# release images with local-services/installation.yaml on one machine, as an
# operator does, and checks that the kernel is ready and lists the content of
# a tenant whose API credential the image issued, that a learner's launch
# from the test learning platform through the tool shows the player, that the
# tool serves the player bundle and the stylesheets of its pages, and that an
# administrator the platform's image created opens their invitation link at
# the platform's address and signs in to the staff interface. It stops the
# three, and checks that the kernel answers an import whose last part arrives
# 15 s later, past the 10 s Docker grants by default. Then it publishes the
# three with local-services/installation-proxy.yaml, and checks that Docker is
# told to start again whichever container stops by itself, the bounds of the
# proxy, and that the kernel is reached by its public name inside the services'
# network. While candidates answer, it upgrades that installation with the
# commands of docs/kernel.md, "An installation by Compose", first to a kernel
# that does not start and to a platform that does not migrate. It pauses
# PostgreSQL, and checks what the proxy answers. While others answer, it loses
# PostgreSQL, and then the standby left, and goes on with the commands of
# docs/kernel.md, "Losing a machine". At last it stops the services, and checks
# what the proxy answers.
# docs/kernel.md#installation states what it needs.
#
# kernel/operations#Installation from the image
# lti/tool#Installation from the image
# platform/operations#Installation from the image
# platform/operations#Flood of sign-ins
# platform/operations#Staff of one school
# kernel/operations#Shutdown during a response save
# kernel/operations#Installation by Compose upgraded during an examination
# kernel/operations#New kernel that does not become ready
# kernel/operations#Primary lost during an examination
# kernel/operations#Last standby lost during an examination
# platform/operations#Assessment platform stopped for its migration
# platform/operations#Refusal of a service that cannot reach its database
set -euo pipefail
cd "$(dirname "$0")/.."
# shellcheck source=SCRIPTDIR/lib/bounds.sh
source scripts/lib/bounds.sh
# shellcheck source=SCRIPTDIR/lib/delivery.sh
source scripts/lib/delivery.sh
# shellcheck source=SCRIPTDIR/lib/secret.sh
source scripts/lib/secret.sh

# The bound of each command of Docker but the images' build.
COMMAND_SECONDS=120
# The bound of the administrator's first sign-in, which waits up to 10 s for
# the authenticator's next time step.
SIGN_IN_SECONDS=120
# The bound of each step of an upgrade, whose wait for a kernel is of 30 s.
UPGRADE_SECONDS=300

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
  PROVATIA_POSTGRES_PORT PROVATIA_KERNEL_PORT \
  PROVATIA_LTI_PORT PROVATIA_PLATFORM_PORT PROVATIA_DOMAIN PROVATIA_CERTIFICATE_DIRECTORY PROVATIA_HTTPS_PORT \
  PROVATIA_HTTP_PORT PROVATIA_KERNEL_PUBLIC_URL PROVATIA_LTI_PUBLIC_URL PROVATIA_PLATFORM_PUBLIC_URL
kernel=$PROVATIA_KERNEL_PUBLIC_URL
tool=$PROVATIA_LTI_PUBLIC_URL
platform=$PROVATIA_PLATFORM_PUBLIC_URL

installation() {
  docker compose --file local-services/installation.yaml --file local-services/installation-host-network.yaml \
    --project-name "provatia-installation-test-$$" "$@"
}
published() {
  docker compose --file local-services/installation.yaml --file local-services/installation-proxy.yaml \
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

image_of() {
  echo "provatia-installation-test-$$-$1"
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

# Prints the commands of a shell block of docs/kernel.md: the second argument
# is its number under the heading of the first.
commands_of() {
  awk -v heading="$1" -v block="$2" '
    /^#+ / { here = $0 == heading }
    /^ *```$/ { inside = 0 }
    here && inside && count == block { print; found = 1 }
    here && /^ *```sh$/ { inside = 1; count++ }
    END { if (!found) { print "docs/kernel.md gives no block " block " of " heading > "/dev/stderr"; exit 1 } }
  ' docs/kernel.md
}

# Runs the commands of the argument's shell block of docs/kernel.md, "An
# installation by Compose", whose dumps go to the test's own directory.
upgrade() (
  # The commands of the guide call it.
  # shellcheck disable=SC2329
  installation() {
    (cd "$root" && published "$@")
  }
  commands=$(commands_of "### An installation by Compose" "$1") || exit 1
  cd "$work"
  eval "$commands"
)
REPLACE_KERNEL=2
UPGRADE_OTHERS=3
RESTORE_OTHERS=4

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
# of a shell block of docs/kernel.md: the heading and the number that follow.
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

# Fails unless one container of each service runs, of the image that the
# service has now.
runs_newest() {
  local service
  for service in "$@"; do
    if [ "$(published ps --quiet "$service" </dev/null | xargs docker inspect --format '{{.Image}}')" != \
      "$(docker image inspect --format '{{.Id}}' "$(image_of "$service")")" ]; then
      echo "the upgrade left $service as it was, or beside the earlier one" >&2
      return 1
    fi
  done
}

# A request through the proxy to the service of the first argument.
through_proxy() {
  local service=$1 path=$2
  shift 2
  curl --silent --connect-timeout 10 --max-time 30 --cacert "$certificate" \
    --connect-to "::127.0.0.1:$PROVATIA_HTTPS_PORT" "$@" "https://$service.$PROVATIA_DOMAIN$path"
}

cargo build --locked --package provatia-test-learning-platform
build_images kernel lti-tool platform
bounded "$COMMAND_SECONDS" installation up --detach --wait postgres </dev/null
bounded "$COMMAND_SECONDS" installation run --rm --no-deps kernel migrate </dev/null
bounded "$COMMAND_SECONDS" installation run --rm --no-deps lti-tool migrate </dev/null
bounded "$COMMAND_SECONDS" installation run --rm --no-deps platform migrate </dev/null
bounded "$COMMAND_SECONDS" installation up --detach </dev/null
wait_for 60 probe --fail "$kernel/health/ready"

tenant=$(bounded "$COMMAND_SECONDS" installation run --rm --no-deps kernel tenant create --name "Example School" </dev/null)
credential=$(bounded "$COMMAND_SECONDS" installation run --rm --no-deps kernel credential issue --tenant "$tenant" \
  --scope content:read --scope content:write --scope deliveries:read --scope deliveries:write \
  --scope attempts:read --scope attempts:write --scope events:read --scope results:read \
  --scope results:score </dev/null)
listed=$(api --header "Authorization: Bearer $credential" "$kernel/v1/content")
if [ "$(jq '.data | length' <<<"$listed")" != 0 ]; then
  echo "a new tenant's content is not empty: $listed" >&2
  exit 1
fi
delivery=$(deliver_package content/planets "$kernel" "$credential" "$work" test.xml)

target/debug/provatia-test-learning-platform --listen 127.0.0.1:0 --client-id provatia-tool --deployment-id deployment-1 \
  --login-url "${tool}login" --launch-url "${tool}launch" --key-set-url "${tool}jwks" >"$work/learning-platform" &
learning_platform_pid=$!
wait_for 30 grep --quiet '^token URL' "$work/learning-platform"
issuer=$(sed -n 's/^issuer: //p' "$work/learning-platform")
bounded "$COMMAND_SECONDS" installation run --rm --no-deps --interactive lti-tool platform register \
  --issuer "$issuer" --client-id provatia-tool --deployment-id deployment-1 --key-set-url "$issuer/jwks" \
  --authorization-url "$issuer/authorize" --token-url "$issuer/token" <<<"$credential"
bounded "$COMMAND_SECONDS" installation run --rm --no-deps lti-tool link bind --issuer "$issuer" \
  --deployment-id deployment-1 --resource-link-id link-1 --delivery-id "$delivery" </dev/null
wait_for 60 probe --fail "${tool}configuration"

# The launch, as a browser makes it: the redirects to the learning
# platform's form, and the form's post with the tool's cookie.
form=$(api --location --cookie-jar "$work/cookies" \
  "$issuer/launch?user=learner-1&link=link-1&role=Learner&line_item=false&anonymous=false")
field() {
  sed -n "s/.*name=\"$1\" value=\"\([^\"]*\)\".*/\1/p" <<<"$form"
}
player=$(api --cookie "$work/cookies" --data-urlencode "id_token=$(field id_token)" \
  --data-urlencode "state=$(field state)" "${tool}launch")
if ! grep --quiet '<provatia-player ' <<<"$player"; then
  echo "the launch shows no player: $player" >&2
  exit 1
fi
for file in player/provatia-player.js player/tokens.css pages.css; do
  api --output /dev/null "$tool$file"
done
organization=$(bounded "$COMMAND_SECONDS" installation run --rm --no-deps --interactive platform organization create \
  --name "Example School" <<<"$credential")
invitation=$(bounded "$COMMAND_SECONDS" installation run --rm --no-deps platform staff create-administrator \
  --organization "$organization" --email-address rina@example.org --display-name "Rina Halim" </dev/null)
wait_for 60 probe --fail "${platform}health/ready"
signed_in=$(bounded "$SIGN_IN_SECONDS" node scripts/lib/administrator-sign-in.ts "$invitation" rina@example.org </dev/null)
if [ "$signed_in" != "Rina Halim" ]; then
  echo "the administrator signed in as no staff member of theirs: $signed_in" >&2
  exit 1
fi

# The import, whose archive's last byte is sent 15 s after the rest.
archive=$work/planets.zip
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
if ! wait "$import_pid"; then
  echo "the kernel stopped without an answer to the import in progress" >&2
  exit 1
fi
for container in $(installation ps --all --quiet kernel lti-tool platform </dev/null); do
  status=$(docker inspect --format '{{.State.ExitCode}}' "$container")
  if [ "$status" != 0 ]; then
    echo "$(docker inspect --format '{{.Name}}' "$container") stopped with status $status" >&2
    exit 1
  fi
done

mkdir "$PROVATIA_CERTIFICATE_DIRECTORY"
certificate=$PROVATIA_CERTIFICATE_DIRECTORY/fullchain.pem
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -days 1 -subj "/CN=$PROVATIA_DOMAIN" \
  -addext "subjectAltName=DNS:kernel.$PROVATIA_DOMAIN,DNS:lti.$PROVATIA_DOMAIN,DNS:exams.$PROVATIA_DOMAIN" \
  -keyout "$PROVATIA_CERTIFICATE_DIRECTORY/privkey.pem" -out "$certificate" 2>/dev/null
bounded "$COMMAND_SECONDS" published up --detach </dev/null
for name in kernel lti exams; do
  wait_for 60 through_proxy "$name" /health/ready --fail
done
for expected in "kernel /v1/content 403" "lti /launch 403" "exams /v1/me 403" "exams /staff/ 301"; do
  read -r name path status <<<"$expected"
  answered=$(probe --write-out "%{http_code}" --header "Host: $name.$PROVATIA_DOMAIN" \
    "http://127.0.0.1:$PROVATIA_HTTP_PORT$path")
  if [ "$answered" != "$status" ]; then
    echo "$name answers http://$name.$PROVATIA_DOMAIN$path with $answered, not $status" >&2
    exit 1
  fi
done
containers=$(published ps --all --quiet </dev/null)
for container in $containers; do
  if [ "$(docker inspect --format '{{.HostConfig.RestartPolicy.Name}}' "$container")" != unless-stopped ]; then
    echo "Docker does not start again $(docker inspect --format '{{.Name}}' "$container"), once it stops by itself" >&2
    exit 1
  fi
done
bounded "$COMMAND_SECONDS" node scripts/lib/proxy-bounds.ts "$PROVATIA_HTTPS_PORT" "$PROVATIA_DOMAIN" "$certificate" </dev/null
# The address that has just sent more sign-ins than its bound has few left. The
# proxy's own is another, and has all of its 60.
answered=$(bounded "$COMMAND_SECONDS" published exec --no-TTY proxy curl --silent --show-error \
  --parallel --parallel-immediate --parallel-max 60 --output /dev/null --write-out '%{http_code}\n' \
  --cacert /etc/provatia/certificates/fullchain.pem --connect-to ::127.0.0.1:8443 \
  --json '{"email_address": "nobody@example.org", "password": "the password of nobody", "code": "000000"}' \
  "https://exams.$PROVATIA_DOMAIN/v1/sign-in?[1-60]" </dev/null)
# curl writes 000 for a request without an answer. One whose hash waits for its
# turn too long is answered 503, by the platform and not for its address.
if [ "$(grep --count --invert-match --line-regexp --extended-regexp '429|000' <<<"$answered")" != 60 ]; then
  echo "60 sign-ins at once from another address were answered, by status: $(sort <<<"$answered" | uniq --count)" >&2
  exit 1
fi
bounded "$COMMAND_SECONDS" published exec --no-TTY proxy curl --silent --show-error --fail --output /dev/null \
  --cacert /etc/provatia/certificates/fullchain.pem "https://kernel.$PROVATIA_DOMAIN/health/ready" </dev/null

PROVATIA_CREDENTIAL=$credential node scripts/lib/answering-candidates.ts "$PROVATIA_HTTPS_PORT" "$PROVATIA_DOMAIN" \
  "$certificate" "$delivery" </dev/null >"$work/candidates" &
candidates_pid=$!
wait_for 60 test -s "$work/candidates"

earlier=$(published ps --quiet kernel </dev/null)
release_next kernel 'CMD ["--version"]'
if bounded "$UPGRADE_SECONDS" upgrade "$REPLACE_KERNEL" </dev/null; then
  echo "the upgrade went on with a kernel that does not start" >&2
  exit 1
fi
serving=$(published ps --quiet kernel </dev/null)
if ! grep --quiet "$earlier" <<<"$serving"; then
  echo "the upgrade stopped the earlier kernel for one that does not start" >&2
  exit 1
fi
docker rm --force "$(grep --invert-match "$earlier" <<<"$serving")" >/dev/null
release_next kernel 'CMD ["serve"]'
bounded "$UPGRADE_SECONDS" upgrade "$REPLACE_KERNEL" </dev/null
runs_newest kernel

earlier_lti_tool=$(docker image inspect --format '{{.Id}}' "$(image_of lti-tool)")
earlier_platform=$(docker image inspect --format '{{.Id}}' "$(image_of platform)")
release_next lti-tool 'CMD ["serve"]'
release_next platform 'ENTRYPOINT ["/none"]'
if bounded "$UPGRADE_SECONDS" upgrade "$UPGRADE_OTHERS" </dev/null; then
  echo "the upgrade went on with a platform whose migration failed" >&2
  exit 1
fi
bounded "$UPGRADE_SECONDS" upgrade "$RESTORE_OTHERS" </dev/null
bounded "$COMMAND_SECONDS" published start lti-tool platform </dev/null
for name in lti exams; do
  wait_for 60 through_proxy "$name" /health/ready --fail
done
release_next platform 'ENTRYPOINT ["/usr/local/bin/provatia-platform"]' 'CMD ["serve"]'
bounded "$UPGRADE_SECONDS" upgrade "$UPGRADE_OTHERS" </dev/null
runs_newest kernel lti-tool platform
for name in kernel lti exams; do
  wait_for 60 through_proxy "$name" /health/ready --fail
done

# Back from the new two once they have started. The images of the earlier
# release get their names again, as a build from its checkout gives them.
bounded "$COMMAND_SECONDS" published stop lti-tool platform </dev/null
bounded "$UPGRADE_SECONDS" upgrade "$RESTORE_OTHERS" </dev/null
for service in lti-tool platform; do
  earlier_images+=("$(docker image inspect --format '{{.Id}}' "$(image_of "$service")")")
done
docker tag "$earlier_lti_tool" "$(image_of lti-tool)"
docker tag "$earlier_platform" "$(image_of platform)"
bounded "$COMMAND_SECONDS" published up --detach --no-deps lti-tool platform </dev/null
runs_newest lti-tool platform
for name in lti exams; do
  wait_for 60 through_proxy "$name" /health/ready --fail
done

kill -TERM "$candidates_pid"
if ! wait "$candidates_pid"; then
  echo "the upgrade interrupted an attempt" >&2
  exit 1
fi
candidates_pid=
tail -n 1 "$work/candidates"

bounded "$COMMAND_SECONDS" published pause postgres </dev/null
answered=$(through_proxy kernel /v1/content --header "Authorization: Bearer $credential" --output /dev/null \
  --write-out '%{http_code} %{content_type}')
bounded "$COMMAND_SECONDS" published unpause postgres </dev/null
if [ "$answered" != "503 application/problem+json" ]; then
  echo "the proxy passes on the kernel's refusal without its database as $answered" >&2
  exit 1
fi

# The services' name of the installation's PostgreSQL is the address that
# moves with the primary.
setting_up="### Setting up the servers"
promoting="### Promoting a standby"
on_server a "$setting_up" 1
for name in b c; do
  standbys+=("$(server "$name")")
  docker run --detach --name "$(server "$name")" --network "provatia-installation-test-$$_default" --user postgres \
    --entrypoint sleep "$(docker inspect --format '{{.Config.Image}}' "$(server a)")" infinity >/dev/null
  on_server "$name" "$setting_up" 2
  docker exec "$(server "$name")" bash -c \
    'chmod 700 "$PGDATA" && pg_ctl start --log=/tmp/log --options="-c max_connections=150"' >/dev/null
done
wait_for 60 is_followed_by a 2
for name in a b c; do
  on_server "$name" "$setting_up" 3
done
PROVATIA_CREDENTIAL=$credential node scripts/lib/answering-candidates.ts "$PROVATIA_HTTPS_PORT" "$PROVATIA_DOMAIN" \
  "$certificate" "$delivery" away </dev/null >"$work/away" &
candidates_pid=$!
wait_for 60 test -s "$work/away"
docker kill "$(server a)" >/dev/null
declare -A held=()
for name in b c; do
  held[$name]=$(on_server "$name" "$promoting" 1)
done
primary=b standby=c
if [ "$(docker exec "$(server b)" psql --username=postgres --tuples-only --no-align \
  --command="SELECT '${held[b]}'::pg_lsn < '${held[c]}'")" = t ]; then
  primary=c standby=b
fi
on_server "$primary" "$promoting" 2
docker network disconnect "provatia-installation-test-$$_default" "$(server "$primary")"
docker network connect --alias postgres "provatia-installation-test-$$_default" "$(server "$primary")"
wait_for 60 is_followed_by "$primary" 1
for name in kernel lti exams; do
  wait_for 60 through_proxy "$name" /health/ready --fail
done
docker kill "$(server "$standby")" >/dev/null
waiting="### When answers wait for a standby"
on_server "$primary" "$waiting" 1
on_server "$primary" "$waiting" 2
wait_for 60 through_proxy kernel /health/ready --fail
kill -TERM "$candidates_pid"
if ! wait "$candidates_pid"; then
  echo "an answer acknowledged before the loss of a server is missing" >&2
  exit 1
fi
candidates_pid=
tail -n 1 "$work/away"

bounded "$COMMAND_SECONDS" published stop kernel lti-tool platform </dev/null
for name in kernel lti exams; do
  answered=$(through_proxy "$name" / --write-out '%{http_code} %{content_type}')
  # 502 where the address of the stopped service refuses, 504 where nothing
  # answers at it.
  for expected in "Reload it in a minute." "Muat ulang satu menit lagi." "^50[24] text/html$"; do
    if ! grep --quiet "$expected" <<<"$answered"; then
      echo "while $name is stopped, the proxy answers without \"$expected\": $answered" >&2
      exit 1
    fi
  done
done
echo "the installation's kernel is ready and lists a tenant's content, its LTI tool shows a learner the player and serves its files, and its assessment platform signs in the administrator its image created; the proxy bounds what one address asks of each, an upgrade interrupts no attempt, and the loss of a server of PostgreSQL loses no acknowledged answer"
