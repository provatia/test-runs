#!/usr/bin/env bash
# Installs the kernel, the assessment platform, and the LTI tool from their
# release images on one machine with installation/installation.sh, as an
# operator does, and tries what such an installation promises. The end of the
# file lists the steps, each of which goes on with what those before it left.
# docs/installing.md states what it needs.
set -euo pipefail
cd "$(dirname "$0")/../.."
# shellcheck source=SCRIPTDIR/../../scripts/lib/services.sh
source scripts/lib/services.sh

# The bound of each command of Docker but the images' build.
COMMAND_TIMEOUT_SECONDS=120
# The bound of the administrator's first sign-in, which waits up to 10 s for
# the authenticator's next time step, and of the examination they publish.
ADMINISTRATOR_TIMEOUT_SECONDS=120
# Its candidates: more than start while the installation is backed up.
CANDIDATES=600
# The bound of a command of the script, or of a block of the guide's commands,
# whose longest waits, for the services of an upgrade, are of 30 and 60 s.
BLOCK_TIMEOUT_SECONDS=300

work=$(mktemp -d)
root=$PWD
candidates_pid=
standbys=()
domain=provatia.test
# What the script and Compose take from their environment.
export COMPOSE_PROJECT_NAME=provatia-installation-test-$$
PROVATIA_POSTGRES_PORT=$(free_port)
PROVATIA_KERNEL_PORT=$(free_port)
PROVATIA_LTI_PORT=$(free_port)
PROVATIA_PLATFORM_PORT=$(free_port)
PROVATIA_HTTPS_PORT=$(free_port)
PROVATIA_HTTP_PORT=$(free_port)
export PROVATIA_POSTGRES_PORT PROVATIA_KERNEL_PORT PROVATIA_LTI_PORT PROVATIA_PLATFORM_PORT PROVATIA_HTTPS_PORT \
  PROVATIA_HTTP_PORT
# The settings of the installation as its proxy publishes it, and of the same
# one on the host's network, for browsers and a learning platform that do not
# know the proxy's certificate. Each step uses the one before it. An operator
# may name a directory with spaces.
proxied="$work/behind the proxy"
shared=$work/shared
export PROVATIA_INSTALLATION_DIRECTORY=$proxied
kernel=http://127.0.0.1:$PROVATIA_KERNEL_PORT
tool=http://127.0.0.1:$PROVATIA_LTI_PORT/
platform=http://127.0.0.1:$PROVATIA_PLATFORM_PORT/

# An authority of the institution's own, which this machine trusts beside the
# public ones, as whatever reads this variable does.
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -days 1 -subj "/CN=Example School" \
  -addext keyUsage=critical,keyCertSign -keyout "$work/authority-key.pem" -out "$work/authority.pem" 2>/dev/null
machine_authorities=${SSL_CERT_FILE:-/etc/ssl/certs/ca-certificates.crt}
export SSL_CERT_FILE=$work/authorities.pem
cat "$machine_authorities" "$work/authority.pem" >"$SSL_CERT_FILE"
# Has it issue a certificate, <name>.pem, and its key, <name>-key.pem, for the
# days given and the subject alternative names, if any.
issue() {
  openssl req -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -subj "/CN=*.$domain" \
    ${3:+-addext "subjectAltName=$3"} -keyout "$work/$1-key.pem" 2>/dev/null |
    openssl x509 -req -CA "$work/authority.pem" -CAkey "$work/authority-key.pem" -copy_extensions copy \
      -days "$2" -out "$work/$1.pem" 2>/dev/null
}
# Certificates that an operator brings, in files that links lead to, as in the
# directory of certbot.
issue live 1 "DNS:kernel.$domain,DNS:lti.$domain,DNS:exams.$domain"
issue expired 0 "DNS:kernel.$domain,DNS:lti.$domain,DNS:exams.$domain"
issue nameless 1
for one in live expired nameless; do
  mkdir "$work/$one"
  ln -s "../$one.pem" "$work/$one/fullchain.pem"
  ln -s "../$one-key.pem" "$work/$one/privkey.pem"
done
mkdir "$work/backups"
# curl, the script's too, finds the names of the domain at the proxy.
export CURL_HOME=$work
printf "connect-to = \"%s.$domain:443:127.0.0.1:$PROVATIA_HTTPS_PORT\"\n" kernel lti exams >"$work/.curlrc"

# A machine that serves has none of these, and each fails here.
#
# services/operations#Host without the tools that build
mkdir "$work/absent"
for program in pnpm npm node cargo; do
  ln -s "$(type -P false)" "$work/absent/$program"
done
operate() {
  PATH=$work/absent:$PATH "$root/installation/installation.sh" "$@"
}
installation() {
  operate compose "$@"
}
authority() {
  PEBBLE_DIRECTORY=$work/pebble docker compose --project-name "$COMPOSE_PROJECT_NAME-authority" \
    --file installation/test/compose.authority.yaml "$@"
}
cleanup() {
  local status=$? named
  if ((status != 0)); then
    installation logs --no-color --tail 20 >&2 || true
  fi
  # Before the installation goes, since a command of its script would go on
  # with it; the candidates at once, who would wait for a last answer.
  [ -z "$candidates_pid" ] || kill -KILL "$candidates_pid" 2>/dev/null || true
  stop_started
  # Told to stop, that script takes back what it did, an upgrade by starting the
  # earlier services, and keeps its lock until it has ended.
  flock --timeout 120 "$PROVATIA_INSTALLATION_DIRECTORY" true || true
  if ((${#standbys[@]} != 0)); then
    docker rm --force --volumes "${standbys[@]}" >/dev/null 2>&1 || true
  fi
  installation down --volumes --remove-orphans >/dev/null 2>&1 || true
  authority down >/dev/null 2>&1 || true
  mapfile -t named < <(
    docker image ls --quiet --filter "reference=$COMPOSE_PROJECT_NAME-*"
    docker image ls --quiet --filter "label=$COMPOSE_PROJECT_NAME"
  )
  docker image rm --force "${named[@]}" >/dev/null 2>&1 || true
  rm -rf "$work"
}
trap cleanup EXIT

fail() {
  echo "$1" >&2
  exit 1
}

# Runs a command of a service's image, after the options of `run`, if any.
run_image() {
  bounded "$COMMAND_TIMEOUT_SECONDS" installation run --rm --no-deps "$@"
}

image_of() {
  echo "$COMPOSE_PROJECT_NAME-$1"
}

# Fails unless the script refuses a command with status 2, for the reason of
# the first argument, and leaves the settings and the containers as they were.
refuses() {
  local reason=$1 status=0 before
  shift
  before=$(state)
  bounded "$BLOCK_TIMEOUT_SECONDS" operate "$@" >"$work/refusal" 2>&1 || status=$?
  if ((status != 2)) || ! grep --quiet --fixed-strings "$reason" "$work/refusal"; then
    fail "the script answers $1 with status $status, and not that \"$reason\": $(<"$work/refusal")"
  fi
  [ "$(state)" = "$before" ] || fail "the script changed something, and refused $1"
}
# Fails unless a command of the script fails with status 1, for the reason of
# the first argument.
fails() {
  local reason=$1 status=0
  shift
  bounded "$BLOCK_TIMEOUT_SECONDS" operate "$@" </dev/null >"$work/failure" 2>&1 || status=$?
  if ((status != 1)) || ! grep --quiet --fixed-strings "$reason" "$work/failure"; then
    fail "the script ends $1 with status $status, and not since \"$reason\": $(<"$work/failure")"
  fi
}
state() {
  cat "$PROVATIA_INSTALLATION_DIRECTORY/installation.env" 2>/dev/null || true
  docker ps --all --quiet --no-trunc --filter "label=com.docker.compose.project=$COMPOSE_PROJECT_NAME" | sort
}
# The volumes of the installation, each with the time it was made.
volumes() {
  docker volume ls --quiet --filter "label=com.docker.compose.project=$COMPOSE_PROJECT_NAME" |
    xargs docker volume inspect --format '{{.Name}} {{.CreatedAt}}'
}

# Asks a database of the installation, as its superuser.
ask_database() {
  installation exec --no-TTY postgres psql --username=postgres --dbname="$1" --tuples-only --no-align \
    --command="$2" </dev/null
}

# A request through the proxy to the service of the first argument.
through_proxy() {
  local service=$1 path=$2
  shift 2
  curl --silent --connect-timeout 10 --max-time 30 "$@" "https://$service.$domain$path"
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
    "$domain" "$SSL_CERT_FILE" "$delivery" "$@" </dev/null >"$work/candidates" &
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

# Prints the commands of a shell block of the operator's guides, which are
# docs/installing.md, docs/operating.md, and docs/lti-tool.md: the second
# argument is its number under the heading of the first.
commands_of() {
  awk -v heading="$1" -v block="$2" '
    /^#+ / { here = $0 == heading }
    /^ *```$/ { inside = 0 }
    here && inside && count == block { print; found = 1 }
    here && /^ *```sh$/ { inside = 1; count++ }
    END { if (!found) { print "the guide gives no block " block " of " heading > "/dev/stderr"; exit 1 } }
  ' "$root/docs/installing.md" "$root/docs/operating.md" "$root/docs/lti-tool.md"
}

# Runs the commands of a shell block of the guide, given by its heading and
# its number, in the test's own directory, to which their files go, with the
# test's addresses of the kernel and of the learning platform for the guide's.
# The script is found there as in a checkout.
ln -s "$root/installation" "$work/installation"
follow() (
  commands=$(commands_of "$1" "$2" |
    sed "s#https://kernel\.example\.org#$kernel#; s#https://platform\.example#${issuer:-}#") || exit 1
  cd "$work"
  eval "$commands"
)

# Starts the authority that certbot asks, by a file of certbot's own settings,
# as docs/installing.md says of another than Let's Encrypt. The institution
# runs it too: what issues, and what the certificate of its own address is
# of, this machine alone trusts.
start_authority() {
  local port management_port address
  port=$(free_port)
  management_port=$(free_port)
  address=$(docker network inspect bridge --format '{{(index .IPAM.Config 0).Gateway}}')
  mkdir "$work/pebble"
  issue pebble/server 1 "IP:127.0.0.1,IP:$address"
  jq --null-input --arg port "$port" --arg management "$management_port" --argjson http "$PROVATIA_HTTP_PORT" '{ pebble: {
    listenAddress: "0.0.0.0:\($port)", managementListenAddress: "127.0.0.1:\($management)", httpPort: $http,
    certificate: "/pebble/server.pem", privateKey: "/pebble/server-key.pem" } }' >"$work/pebble/configuration.json"
  bounded "$COMMAND_TIMEOUT_SECONDS" authority up --detach </dev/null
  root_of_authority >>"$SSL_CERT_FILE"
  echo "server = https://$address:$port/dir" >"$work/cli.ini"
}

# Prints the root of what the authority issues, another each time it starts.
root_of_authority() {
  local at
  at=$(jq --raw-output .pebble.managementListenAddress "$work/pebble/configuration.json")
  wait_for 30 probe --fail "https://$at/roots/0"
  api "https://$at/roots/0"
}

# Puts the settings of certbot where an operator does, and nothing else.
name_authority() {
  rm -rf "$proxied/certificates"
  mkdir -p "$proxied/certificates"
  cp "$work/cli.ini" "$proxied/certificates/"
}

# Fails unless the script fails to install, for the reason of the first
# argument, and leaves no settings, no container, and no image.
fails_to_install() {
  fails "$1" install "${@:2}"
  [ -z "$(state)$(docker image ls --quiet --filter "reference=$COMPOSE_PROJECT_NAME-*")" ] ||
    fail "something is left of an installation that failed"
}

# One command installs what the proxy publishes, without the LTI tool, with a
# certificate that it obtains, and refuses where it cannot, has, or is at it.
# One that an operator brings is copied.
#
# services/operations#New host
# services/operations#Given twice
# services/operations#Given again while it builds
# services/operations#Port that is taken
# services/operations#Certificate that cannot serve
# services/operations#Name that leads elsewhere
# services/operations#Installation without it
install_services() {
  local tools installing listening
  start_authority
  node --eval "net.createServer().listen($PROVATIA_HTTPS_PORT, '127.0.0.2')" &
  listening=$!
  wait_for 10 bash -c ": >/dev/tcp/127.0.0.2/$PROVATIA_HTTPS_PORT" 2>/dev/null
  refuses "listens at 127.0.0.2:$PROVATIA_HTTPS_PORT" install "$domain" "$work/live" </dev/null
  kill "$listening"
  wait "$listening" 2>/dev/null || true
  refuses "does not cover kernel.example.org" install example.org "$work/live" </dev/null
  refuses "has expired" install "$domain" "$work/expired" </dev/null
  refuses "has no subject alternative name" install "$domain" "$work/nameless" </dev/null
  SSL_CERT_FILE=$machine_authorities refuses "This machine does not trust the certificate" \
    install "$domain" "$work/live" </dev/null

  name_authority
  fails_to_install "lookup kernel.elsewhere.test" elsewhere.test
  grep --quiet "lookup exams.elsewhere.test" "$work/failure" || fail "one of two names that lead elsewhere is not named"
  mkdir "$work/unbuilt"
  # shellcheck disable=SC2016 # The shell of the script printed expands them.
  printf '#!/bin/sh\n[ "$2" != build ] || exit 1\nexec "%s" "$@"\n' "$(command -v docker)" >"$work/unbuilt/docker"
  chmod +x "$work/unbuilt/docker"
  PATH=$work/unbuilt:$PATH fails_to_install "The images were not built" "$domain" "$work/live"
  cmp "$proxied/certificates/fullchain.pem" "$work/live.pem"
  cmp "$proxied/certificates/privkey.pem" "$work/live-key.pem"

  (trap '' INT; bounded 3600 operate install "$domain") </dev/null >"$work/installed" &
  installing=$!
  wait_for 120 grep --quiet "Building the images" "$work/installed"
  refuses "Another command is at work on this installation" install "$domain" </dev/null
  wait "$installing" || fail "the services were not installed: $(<"$work/installed")"
  cat "$work/installed"
  through_proxy exams /health/ready --fail --output /dev/null
  [ "$(stat -c '%a %U' "$proxied" "$proxied/installation.env" | sort --unique)" = "$(printf '%s\n' "600 $(id -un)" "700 $(id -un)")" ] ||
    fail "others than who installs can read the secrets"
  refuses "There is an installation already" install "$domain" </dev/null

  tools=$(installation ps --all --format '{{.Service}}' </dev/null
    installation exec --no-TTY postgres psql --username=postgres --tuples-only --no-align \
      --command="SELECT rolname FROM pg_roles UNION ALL SELECT datname FROM pg_database" </dev/null)
  ! grep lti <<<"$tools" || fail "an installation without the LTI tool has something of it"
}

# The kernel lists the content of a tenant whose API credential its image
# issued.
#
# services/operations#Kernel run from its image
deliver_test() {
  local tenant listed
  tenant=$(bounded "$COMMAND_TIMEOUT_SECONDS" installation run --rm --no-deps kernel tenant create --name "Example School" </dev/null)
  credential=$(bounded "$COMMAND_TIMEOUT_SECONDS" installation run --rm --no-deps kernel credential issue --tenant "$tenant" \
    "${SCOPES[@]/#/--scope=}" </dev/null)
  listed=$(api --header "Authorization: Bearer $credential" "https://kernel.$domain/v1/content")
  [ "$(jq '.data | length' <<<"$listed")" = 0 ] || fail "a new tenant's content is not empty: $listed"
  delivery=$(deliver_package content/planets "https://kernel.$domain" "$credential" "$work" test.xml)
}

# While candidates answer, one command adds the LTI tool, with its name in the
# certificate, and goes on where it was cut off before its end. It waits until
# the installation has its certificate renewed, by an authority that takes
# seconds for it.
#
# services/operations#Added while candidates answer
# services/operations#Added while the certificate is renewed
add_lti_tool() {
  local renewal="$proxied/certificates/renewal/provatia.conf" renewing
  start_candidates
  # A setting of certbot, by which it is due at any time.
  sed -i '1i renew_before_expiry = 99 days' "$renewal"
  authority pause
  installation exec --no-TTY certificate /etc/nginx/certificate.sh once </dev/null >/dev/null &
  renewing=$!
  wait_for 30 test -e "$proxied/certificates/.certbot.lock"
  (sleep 5 && authority unpause) &
  bounded 3600 operate add-lti-tool </dev/null
  wait "$renewing" || fail "the certificate is not renewed while the LTI tool is added"
  sed -i '/^renew_before_expiry/d' "$renewal"
  sed -i '$d' "$proxied/installation.env"
  bounded 3600 operate add-lti-tool </dev/null
  through_proxy lti /configuration --fail --output /dev/null
  stop_candidates "adding the LTI tool interrupted an attempt"
  refuses "has the LTI tool already" add-lti-tool </dev/null
}

# Each image names what it is built from, for a lawyer and for a scanner.
#
# services/operations#What an image is built from
read_notices() {
  local service held=$work/notices part
  mkdir "$held"
  for service in kernel lti-tool platform; do
    installation cp "$service:/usr/share/doc/provatia-$service" "$held" </dev/null
    jq --raw-output '.components[] | "\(.name) v\(.version)"' "$held/provatia-$service/provatia-$service.cdx.json" \
      >"$held/named"
    for part in axum musl ca-certificates-bundle; do
      grep "^$part v[0-9]" "$held/named" >"$held/part" || fail "the bill of the $service's image does not name $part"
      grep --quiet --line-regexp --file="$held/part" <(sed 's/ (.*//' "$held/provatia-$service/third-party-notices.txt") ||
        fail "the image of the $service has no notice of $part"
    done
  done
}

# The proxy serves another certificate while candidates answer, and nobody
# gives a command: one that an operator put in the place of the last, once the key
# beside it is its own, one that was due, which the installation renews by itself,
# after its machine has started again too, and one issued to a copied directory.
#
# services/operations#Certificate that is due
# services/operations#Certificate of a copied installation
# services/operations#Certificate replaced by hand
renew_certificate() {
  local obtained brought renewed
  start_candidates
  obtained=$(served_certificate)
  cp --remove-destination "$work/live.pem" "$proxied/certificates/fullchain.pem"
  wait_for 90 proxy_says "key values mismatch"
  [ "$(served_certificate)" = "$obtained" ] || fail "the proxy serves a certificate whose key is not there"
  cp --remove-destination "$work/live-key.pem" "$proxied/certificates/privkey.pem"
  wait_for 90 serves_another_than "$obtained"
  brought=$(served_certificate)
  [ "$brought" = "$(openssl x509 -in "$work/live.pem" -noout -fingerprint)" ] ||
    fail "the proxy serves another certificate than the one that the operator put there"
  fails "ends within 10 days" check

  # A setting of certbot, by which it is due at any time.
  sed -i '1i renew_before_expiry = 99 days' "$proxied/certificates/renewal/provatia.conf"
  bounded "$COMMAND_TIMEOUT_SECONDS" installation restart certificate </dev/null
  wait_for 120 serves_another_than "$brought"
  [ "$(served_certificate)" != "$obtained" ] || fail "the certificate that was due is served again"

  # As the directory is on a machine to which scp copied it.
  renewed=$(served_certificate)
  cp -RL "$proxied/certificates" "$work/followed"
  rm -rf "$proxied/certificates"/*
  cp -R "$work/followed/." "$proxied/certificates/"
  bounded "$COMMAND_TIMEOUT_SECONDS" installation restart certificate </dev/null
  wait_for 120 serves_another_than "$renewed"
  wait_behind_proxy kernel lti exams
  stop_candidates "the renewal of the certificate interrupted an attempt"
}
served_certificate() {
  openssl s_client -connect "127.0.0.1:$PROVATIA_HTTPS_PORT" -servername "exams.$domain" </dev/null 2>/dev/null |
    openssl x509 -noout -fingerprint
}
serves_another_than() {
  local served
  served=$(served_certificate) && [ "$served" != "$1" ]
}
proxy_says() {
  grep --quiet --fixed-strings "$1" < <(installation logs --no-color proxy </dev/null 2>&1)
}

# The same installation goes on, on the host's network.
share_network() {
  mkdir -p "$shared"
  cp -R "$proxied/installation.env" "$proxied/containers" "$shared/"
  cat >>"$shared/installation.env" <<END
COMPOSE_FILE=$root/installation/compose.yaml:$root/installation/test/compose.host-network.yaml
PROVATIA_KERNEL_PUBLIC_URL=$kernel
PROVATIA_LTI_PUBLIC_URL=$tool
PROVATIA_PLATFORM_PUBLIC_URL=$platform
END
  PROVATIA_INSTALLATION_DIRECTORY=$shared
  bounded "$COMMAND_TIMEOUT_SECONDS" installation up --detach --remove-orphans </dev/null
  wait_for 60 probe --fail "$kernel/health/ready"
}

# A learner's launch from the test learning platform, which is registered with
# a tenant of its own, shows the player, whose bundle and stylesheets the tool
# serves.
#
# services/operations#LTI tool run from its image
launch_learner() {
  local issuer quiz form player file
  wait "$compiling" || fail "the test learning platform was not compiled: $(<"$work/compiled")"
  target/debug/provatia-test-learning-platform --listen 127.0.0.1:0 --client-id provatia-tool \
    --deployment-id deployment-1 --login-url "${tool}login" --launch-url "${tool}launch" \
    --key-set-url "${tool}jwks" >"$work/learning-platform" &
  wait_for 30 grep --quiet '^token URL' "$work/learning-platform"
  issuer=$(sed -n 's/^issuer: //p' "$work/learning-platform")
  bounded "$BLOCK_TIMEOUT_SECONDS" follow "### An organisation that has the assessment platform too" 1 </dev/null
  run_image --interactive lti-tool platform register --issuer "$issuer" --client-id provatia-tool \
    --deployment-id deployment-1 --key-set-url "$issuer/jwks" --authorization-url "$issuer/authorize" \
    --token-url "$issuer/token" <"$work/credential.txt"
  cp "$work/planets.zip" "$work/test.zip"
  bounded "$BLOCK_TIMEOUT_SECONDS" follow "### An organisation that has the assessment platform too" 2 </dev/null >/dev/null
  quiz=$(deliver_package content/planets "$kernel" "$(<"$work/courses.txt")" "$work" test.xml)
  run_image lti-tool link bind --issuer "$issuer" --deployment-id deployment-1 --resource-link-id link-1 \
    --delivery-id "$quiz" </dev/null
  wait_for 60 probe --fail "${tool}configuration"
  api --output /dev/null "${tool}jwks"
  wait_for 10 follow "### In a private network" 1 >/dev/null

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

# The guide's commands say what a learner scored, write down what is held of a
# learning platform, and erase the learner.
take_data_out() {
  # shellcheck disable=SC2034 # The commands of the guide expand it.
  local issuer tenant attempt subject=learner-1
  issuer=$(sed -n 's/^issuer: //p' "$work/learning-platform")
  tenant=$(run_image lti-tool platform list </dev/null | jq --raw-output .tenant)
  bounded "$BLOCK_TIMEOUT_SECONDS" follow "## Taking data out" 1 </dev/null
  attempt=$(jq --raw-output '.attempt // empty' "$work/lti.jsonl")
  api --request POST --header "Authorization: Bearer $(<"$work/credential.txt")" \
    "$kernel/v1/attempts/$attempt/termination" >/dev/null
  bounded "$BLOCK_TIMEOUT_SECONDS" follow "### The learner of a refused score" 3 </dev/null |
    jq --exit-status '.base.float == 0' >/dev/null || fail "the guide's commands do not say that a learner without an answer scored 0"

  run_image kernel credential issue --tenant "$tenant" --scope results:read --scope content:read </dev/null >"$work/leaving.txt"
  bounded "$BLOCK_TIMEOUT_SECONDS" follow "### A learning platform that leaves" 1 </dev/null
  [ -s "$work/results/$attempt.json" ] || fail "the guide's commands leave out the result of a learner"
  compgen -G "$work/tests/*.zip" >/dev/null || fail "the guide's commands leave out the tests"
  bounded "$BLOCK_TIMEOUT_SECONDS" follow "### Erasing a learner" 1 </dev/null >/dev/null
}

# One command creates an organisation, for which the assessment platform asks
# the kernel at its public address, whose certificate no public authority
# issued. It refuses the name of an organisation, one that another operator
# made while it asked too, and leaves nothing of one whose administrator is
# refused.
#
# services/operations#First organisation under an authority of the institution's own
# services/operations#Name of an existing organisation
# services/operations#Address in use
create_organisation() {
  local held
  held=$(ask_database provatia "SELECT count(*) FROM tenants")
  refuses "There is an organisation of this name already" new-customer < <(
    echo "example school"
    printf '%s\n' "Example School" "Rina Halim" rina@example.org |
      bounded "$BLOCK_TIMEOUT_SECONDS" operate new-customer | tail -n 1 >"$work/invitation"
    printf '%s\n' "Rina Halim" rina@example.org
  )
  refuses "another staff member has the email address" new-customer \
    < <(printf '%s\n' "Second School" "Rina Halim" Rina@example.org)
  [ "$(ask_database provatia "SELECT count(*) FROM tenants")" = "$((held + 1))" ] &&
    [ "$(ask_database provatia_platform "SELECT name FROM organization_directory")" = "Example School" ] ||
    fail "something is left of an organisation whose administrator was refused"
}

# Its administrator opens the invitation link that the command printed, signs
# in to the staff interface, and publishes an examination.
#
# services/operations#Assessment platform run from its image
sign_administrator_in() {
  local invitation
  invitation=$(<"$work/invitation")
  wait_for 60 probe --fail "${platform}health/ready"
  PROVATIA_PLATFORM_PUBLIC_URL=$platform bounded "$ADMINISTRATOR_TIMEOUT_SECONDS" \
    node installation/test/administrator.ts "${invitation/#"https://exams.$domain/"/$platform}" rina@example.org \
    "$CANDIDATES" </dev/null >"$work/administrator"
  [ "$(head -n 1 "$work/administrator")" = "Rina Halim" ] ||
    fail "the administrator signed in as no staff member of theirs: $(head -n 1 "$work/administrator")"
  tail -n +2 "$work/administrator" >"$work/access-codes"
}

# A backup that is killed half-way is none, nor is one that the disk does not
# take.
#
# services/operations#Backup cut off
# services/operations#Disk that fails
cut_backup_off() {
  local pid
  mkdir "$work/cut-off"
  (trap '' INT; bounded "$BLOCK_TIMEOUT_SECONDS" operate backup "$work/cut-off") </dev/null &
  pid=$!
  wait_for 60 has_unfinished_backup
  flock --nonblock --shared "$PROVATIA_INSTALLATION_DIRECTORY" true ||
    fail "a backup keeps an operator from starting what is away"
  cut_off "$pid"
  has_unfinished_backup || fail "the backup had ended before it was cut off"
  refuses "is no whole backup" restore "$work/cut-off"/*.unfinished </dev/null

  mkdir "$work/failing"
  ln -s "$(type -P false)" "$work/failing/sync"
  if PATH=$work/failing:$PATH bounded "$BLOCK_TIMEOUT_SECONDS" operate backup "$work/cut-off" </dev/null; then
    fail "a backup is called written that the disk did not take"
  fi
  [ -z "$(ls "$work/cut-off")" ] || fail "a backup is left that the disk did not take: $(ls "$work/cut-off")"
}
# A restoration that is killed once it has copied the files, but for what names
# the installation, leaves a kernel that does not start.
#
# services/operations#Restoration cut off
cut_restoration_off() {
  local pid
  mkdir "$work/held"
  # shellcheck disable=SC2016 # The shell of the script printed expands them.
  printf '#!/bin/sh\ncase "$*" in\n*" cp --archive - kernel:"*)\n  [ ! -e "%s" ] || { touch "%s"; sleep 600; }\n  touch "%s" ;;\nesac\nexec "%s" "$@"\n' \
    "$work/held/files" "$work/held/last" "$work/held/files" "$(command -v docker)" >"$work/held/docker"
  chmod +x "$work/held/docker"
  (trap '' INT; PATH=$work/held:$PATH bounded 3600 operate restore "$1") </dev/null &
  pid=$!
  wait_for 600 test -e "$work/held/last"
  cut_off "$pid"
  bounded "$COMMAND_TIMEOUT_SECONDS" installation up --detach --no-recreate postgres kernel </dev/null
  wait_for 60 kernel_lacks_its_mark
  ! probe --fail "$kernel/health/ready" || fail "the kernel serves what a restoration left that was cut off"
  bounded "$COMMAND_TIMEOUT_SECONDS" installation down --volumes </dev/null
}
kernel_lacks_its_mark() {
  grep --quiet "it lacks installations/" <<<"$(installation logs kernel </dev/null 2>&1)"
}
has_unfinished_backup() {
  [[ $(ls "$work/cut-off") == *.unfinished ]]
}
# Kills a command of the script. What it was starting at that moment may go on
# for a few seconds, and holds the installation until then.
cut_off() {
  kill_tree "$1"
  wait "$1" 2>/dev/null || true
  wait_for 60 flock --nonblock "$PROVATIA_INSTALLATION_DIRECTORY" true
}
kill_tree() {
  local child
  for child in $(pgrep -P "$1"); do
    kill_tree "$child"
  done
  kill -KILL "$1" 2>/dev/null || true
}

# While candidates start their examination, one command backs the
# installation up. Another restores it once everything it held is deleted, its
# certificate too, and not before, and each candidate goes on, one of them on a
# page that was open all the time. With a copy of
# the certificate, it asks no authority for another, and it finds the
# services, though no name leads to this machine. Until the operator has
# confirmed, no service is there but PostgreSQL, no closed examination and no
# photo is due, the events go on beyond those that anybody may have read, and
# no other command changes the installation. The backup is as from before the
# LTI tool was added.
#
# services/operations#Backup while candidates start
# services/operations#Restoration on a new host
# services/operations#Certificate issued that the host does not trust
# services/operations#Restoration for practice
# services/operations#Files that only their owner can open
# services/operations#Backup from before the LTI tool
# services/operations#Installation in use
# services/operations#Backup that lacks a file
# services/operations#Docker that does not say what it holds
# services/operations#Backup of the night during a restoration
restore_backup() {
  local backup held issuer restoring
  ask_database provatia_platform "UPDATE organizations SET examination_retention_days = 30,
    examination_retention_set_at = now() - interval '1 year',
    examination_retention_set_by = (SELECT staff_member_id FROM staff_members LIMIT 1);
    INSERT INTO candidate_photos SELECT organization_id, candidate_record_id, '', now() - interval '1 year', now()
      FROM candidate_records LIMIT 1" >/dev/null
  bounded "$COMMAND_TIMEOUT_SECONDS" installation stop lti-tool </dev/null
  ask_database postgres "DROP DATABASE provatia_lti" >/dev/null
  ask_database postgres "DROP ROLE provatia_lti_registration, provatia_lti_directory, provatia_lti" >/dev/null
  pnpm --silent --filter "@provatia/attempt-controller..." build >/dev/null
  node installation/test/examination-candidates.ts "$platform" start <"$work/access-codes" >"$work/started" &
  candidates_pid=$!
  wait_for 60 test -s "$work/started"
  bounded "$BLOCK_TIMEOUT_SECONDS" operate backup "$work/backups" </dev/null
  kill -TERM "$candidates_pid"
  wait_for 60 grep --quiet "the page has gone on" "$work/started"
  tail -n 2 "$work/started"
  backup=$(echo "$work/backups"/*)
  [ -n "$(find "$backup" -prune -perm 700)" ] || fail "others than who backs up can open the backup"
  refuses "This installation holds the organisations Example School" restore "$backup" </dev/null
  mkdir "$work/2027-01-11T0215"
  ln "$backup"/{databases.tar.gz,objects.tar} "$work/2027-01-11T0215"
  refuses "it lacks installation.tar" restore "$work/2027-01-11T0215" </dev/null
  mkdir "$work/silent"
  # shellcheck disable=SC2016 # The shell of the script printed expands them.
  printf '#!/bin/sh\n[ "$1" != volume ] || exit 1\nexec "%s" "$@"\n' "$(command -v docker)" >"$work/silent/docker"
  chmod +x "$work/silent/docker"
  # While its services run, the installation is safe behind its ports.
  bounded "$COMMAND_TIMEOUT_SECONDS" installation stop </dev/null
  held=$(volumes)
  if PATH=$work/silent:$PATH bounded "$BLOCK_TIMEOUT_SECONDS" operate restore "$backup" </dev/null; then
    fail "a backup was restored where Docker did not say what it holds"
  fi
  [ "$(volumes)" = "$held" ] || fail "the installation was deleted, since Docker did not say that it is there"

  bounded "$COMMAND_TIMEOUT_SECONDS" installation down --volumes </dev/null
  PROVATIA_INSTALLATION_DIRECTORY=$proxied
  bounded "$COMMAND_TIMEOUT_SECONDS" authority stop </dev/null
  PATH=$work/unbuilt:$PATH fails "The images were not built" restore "$backup"
  bounded "$COMMAND_TIMEOUT_SECONDS" authority start </dev/null
  issuer=$(root_of_authority)
  name_authority
  fails "This machine does not trust the certificate" restore "$backup"
  echo "$issuer" >>"$SSL_CERT_FILE"
  cut_restoration_off "$backup"
  mkfifo "$work/confirmation"
  mkdir "$work/elsewhere"
  # As a copy of the settings made with a umask of 077 has it.
  chmod 700 "$proxied/containers/proxy"
  (trap '' INT; CURL_HOME=$work/elsewhere bounded 3600 operate restore "$backup") \
    <"$work/confirmation" >"$work/restoration" &
  restoring=$!
  exec 7>"$work/confirmation"
  wait_for 600 grep --quiet "Whatever was ended since is back" "$work/restoration"
  # sed puts another file in the place of the settings, as an editor does.
  sed -i 's/^PROVATIA_DOMAIN=/&/' "$proxied/installation.env"
  refuses "Another command is at work on this installation" backup "$work/backups" </dev/null
  [ "$(installation ps --format '{{.Service}}' </dev/null)" = postgres ] ||
    fail "a service started before the operator confirmed: $(installation ps </dev/null)"
  [ "$(ask_database provatia_platform "SELECT examination_retention_set_at > now() - interval '1 hour' FROM organizations
    UNION ALL SELECT min(due_at) > now() + interval '6 days' FROM candidate_photos
    UNION ALL SELECT last_value > 4294967296 FROM events_sequence_seq" | sort --unique)" = t ] ||
    fail "closed examinations or photos are due at the start, or events are recorded at positions that were read"
  [ "$(ask_database provatia "SELECT last_value > 4294967296 FROM events_sequence_seq")" = t ] ||
    fail "the kernel records events at positions that were read"
  echo >&7
  exec 7>&-
  wait "$restoring" || fail "the backup was not restored: $(<"$work/restoration")"
  cat "$work/restoration"
  opens_files_to_containers
  share_network
  wait_for 60 grep --quiet "the page has followed the attempt back" "$work/started"
  wait "$candidates_pid"
  candidates_pid=
  wait_for 60 probe --fail "${platform}health/ready"
  bounded "$COMMAND_TIMEOUT_SECONDS" node installation/test/examination-candidates.ts "$platform" finish \
    <"$work/access-codes"
  wait_for 60 probe --fail "${tool}health/ready"
  [ "$(ask_database provatia_lti "SELECT count(*) FROM registrations")" = 0 ] ||
    fail "the LTI tool, which the backup does not hold, knows a learning platform"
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
  bounded "$COMMAND_TIMEOUT_SECONDS" installation stop kernel </dev/null
  bounded "$COMMAND_TIMEOUT_SECONDS" installation stop lti-tool platform </dev/null
  wait "$import_pid" || fail "the kernel stopped without an answer to the import in progress"
  containers=$(installation ps --all --quiet kernel lti-tool platform </dev/null)
  for container in $containers; do
    status=$(docker inspect --format '{{.State.ExitCode}}' "$container")
    [ "$status" = 0 ] || fail "$(docker inspect --format '{{.Name}}' "$container") stopped with status $status"
  done
}

# The proxy publishes the three over HTTPS, and sends no page, no credential,
# and no launch on that came without it. Docker is told to start again
# whichever container stops by itself, and all of them once it starts after a
# crash, and to bound its log. Inside the services' network, the kernel is
# reached by its public name.
#
# services/operations#Installation left to itself
publish_services() {
  local expected name path status answered containers container
  PROVATIA_INSTALLATION_DIRECTORY=$proxied
  bounded "$COMMAND_TIMEOUT_SECONDS" installation up --detach </dev/null
  wait_behind_proxy kernel lti exams
  for expected in "kernel /v1/content 403" "lti /launch 403" "exams /v1/me 403" "exams /staff/ 301"; do
    read -r name path status <<<"$expected"
    answered=$(probe --write-out "%{http_code}" --header "Host: $name.$domain" \
      "http://127.0.0.1:$PROVATIA_HTTP_PORT$path")
    [ "$answered" = "$status" ] ||
      fail "$name answers http://$name.$domain$path with $answered, not $status"
  done
  containers=$(installation ps --all --quiet </dev/null)
  for container in $containers; do
    [ "$(docker inspect --format '{{.HostConfig.RestartPolicy.Name}} {{.HostConfig.LogConfig.Type}}' "$container")" = \
      "always local" ] ||
      fail "Docker does not start $(docker inspect --format '{{.Name}}' "$container") again, or keeps its whole log"
  done
  bounded "$COMMAND_TIMEOUT_SECONDS" installation exec --no-TTY proxy curl --silent --show-error --fail \
    --output /dev/null \
    --cacert /etc/provatia/certificates/fullchain.pem "https://kernel.$domain/health/ready" </dev/null
}

# The proxy bounds what one address asks of each service, and no other
# address has less for it.
#
# platform/operations#Flood of sign-ins
# platform/operations#Staff of one school
exceed_bounds() {
  local answered
  bounded "$COMMAND_TIMEOUT_SECONDS" node installation/test/proxy-bounds.ts "$PROVATIA_HTTPS_PORT" "$domain" "$SSL_CERT_FILE" </dev/null
  # The address that has just sent more sign-ins than its bound has few left.
  # The proxy's own is another, and has all of its 60.
  answered=$(bounded "$COMMAND_TIMEOUT_SECONDS" installation exec --no-TTY proxy curl --silent --show-error \
    --parallel --parallel-immediate --parallel-max 60 --output /dev/null --write-out '%{http_code}\n' \
    --cacert /etc/provatia/certificates/fullchain.pem --connect-to ::127.0.0.1:8443 \
    --json '{"email_address": "nobody@example.org", "password": "the password of nobody", "code": "000000"}' \
    "https://exams.$domain/v1/sign-in?[1-60]" </dev/null)
  # curl writes 000 for a request without an answer. One whose hash waits for
  # its turn too long is answered 503, by the platform and not for its address.
  [ "$(grep --count --invert-match --line-regexp --extended-regexp '429|000' <<<"$answered")" = 60 ] ||
    fail "60 sign-ins at once from another address were answered, by status: $(sort <<<"$answered" | uniq --count)"
}

# Gives the build of the service of the first argument a next release: the one
# installed first, with the instructions of a Dockerfile that follow.
releases=0
release_next() {
  local service=$1
  shift
  mkdir -p "$work/next/$service"
  printf '%s\n' "FROM $(image_of "$service")-installed" "LABEL $COMPOSE_PROJECT_NAME=$((releases += 1))" "$@" \
    >"$work/next/$service/Dockerfile"
}

# Fails unless one container of each service runs, of the image that the
# service has now.
runs_newest() {
  local service
  for service in "$@"; do
    [ "$(installation ps --quiet "$service" </dev/null | xargs docker inspect --format '{{.Image}}')" = \
      "$(docker image inspect --format '{{.Id}}' "$(image_of "$service")")" ] ||
      fail "$service runs another image than its own, or two"
  done
}

images_running() {
  local service
  for service in "$@"; do
    installation ps --quiet "$service" </dev/null | xargs docker inspect --format '{{.Image}}'
  done
}

# Whether an upgrade tries the next release of a service out.
is_tried_out() {
  docker container inspect "$COMPOSE_PROJECT_NAME-tried-$1" >/dev/null 2>&1
}

# Fails unless an upgrade fails for the reason given, and leaves the containers
# of the services named after it as they were, ready, and their images named as
# before.
fails_to_upgrade() {
  local reason=$1 earlier
  shift
  earlier=$(installation ps --quiet "$@" </dev/null)
  rm -rf "$work/backups"/*
  fails "$reason" upgrade
  [ "$(installation ps --quiet "$@" </dev/null)" = "$earlier" ] || fail "the upgrade that failed replaced what served"
  runs_newest "$@"
  keeps_no_image
  wait_behind_proxy kernel lti exams
}

# Fails where an upgrade that has ended still keeps an image by a second name.
keeps_no_image() {
  [ -z "$(docker image ls --quiet --filter "reference=$COMPOSE_PROJECT_NAME-*:earlier")" ] ||
    fail "the upgrade left the images of the earlier release"
}

# While candidates answer, one command upgrades the installation, first to a
# kernel that does not start, to a platform that does not migrate, and to one
# that does not start. Each leaves the earlier release at work, also one that
# follows one that was killed. It goes on where it was killed. The guide goes
# back from the new platform once it has started. What Compose builds of the
# next release is the image installed, with another command.
#
# kernel/operations#Installation by Compose upgraded during an examination
# kernel/operations#New kernel that does not become ready
# services/operations#Platform that does not migrate
# services/operations#Platform that does not start
# services/operations#Platform that a setting stops
# services/operations#Platform of which neither release starts
# services/operations#Checkout at another path
# services/operations#Release that replaces PostgreSQL
# services/operations#Upgrade cut off
# services/operations#Upgrade cut off, and given again in vain
# services/operations#Upgrade beside a command that was cut off
# services/operations#Services started again after an upgrade that was cut off
# services/operations#Services started again beside what was to replace them
# services/operations#Upgrade before any backup
# services/operations#Termination while it starts
upgrade_during_examination() {
  local service pid earlier installed serving started stopped log
  {
    echo "services:"
    for service in kernel lti-tool platform; do
      docker tag "$(image_of "$service")" "$(image_of "$service")-installed" >&2
      release_next "$service"
      printf '  %s:\n    build: !override %s\n' "$service" "$work/next/$service"
    done
  } >"$work/images.yaml"
  # shellcheck disable=SC2016 # The settings are read by a shell.
  echo 'COMPOSE_FILE=$COMPOSE_FILE:'"$work/images.yaml" >>"$proxied/installation.env"
  # What a command in the platform's image leaves where it is cut off as it
  # starts. Made before all that serves, it is not what an upgrade goes back to.
  docker create --name "$COMPOSE_PROJECT_NAME-left" --label "com.docker.compose.project=$COMPOSE_PROJECT_NAME" \
    --label com.docker.compose.service=platform --label com.docker.compose.oneoff=True \
    "$(image_of platform)-installed" >/dev/null
  # The images that serve have one name each, as an operator's do.
  bounded "$COMMAND_TIMEOUT_SECONDS" installation up --detach --no-deps --build kernel lti-tool platform </dev/null
  wait_behind_proxy kernel lti exams

  refuses "An upgrade writes a backup beside the last one" upgrade </dev/null
  rm -rf "$work/backups"/*
  bounded "$BLOCK_TIMEOUT_SECONDS" operate backup "$work/backups" </dev/null
  start_candidates
  release_next kernel 'CMD ["--version"]'
  fails_to_upgrade "The new kernel did not become ready" kernel lti-tool platform

  release_next kernel
  release_next lti-tool
  release_next platform 'ENTRYPOINT ["/none"]'
  fails_to_upgrade "A database was not migrated" lti-tool platform
  runs_newest kernel

  release_next platform 'CMD ["--version"]'
  fails_to_upgrade "The new platform did not become ready" lti-tool platform

  # What keeps both releases from starting: the Compose files of the next, and
  # then a setting. The earlier one was started with neither.
  release_next platform
  cp "$work/images.yaml" "$work/images-well.yaml"
  printf '    environment: {PROVATIA_PLATFORM_PUBLIC_URL: nowhere}\n' >>"$work/images.yaml"
  fails_to_upgrade "The new platform did not become ready" lti-tool platform
  cp "$work/images-well.yaml" "$work/images.yaml"
  cp "$proxied/installation.env" "$work/settings"
  echo 'PROVATIA_PLATFORM_PUBLIC_URL=nowhere' >>"$proxied/installation.env"
  fails_to_upgrade "The new platform did not become ready" lti-tool platform
  grep --quiet PROVATIA_PLATFORM_PUBLIC_URL "$work/failure" ||
    fail "the script does not print why the new platform does not start: $(<"$work/failure")"
  # With the earlier one away, there is none to go on.
  bounded "$COMMAND_TIMEOUT_SECONDS" installation stop platform </dev/null
  rm -rf "$work/backups"/*
  fails "does not become ready either, for the reason in its log above: platform." upgrade
  ! grep --quiet "the earlier one serves" "$work/failure" ||
    fail "the script says that a platform serves which does not: $(<"$work/failure")"
  keeps_no_image
  cat "$work/settings" >"$proxied/installation.env"
  bounded "$COMMAND_TIMEOUT_SECONDS" installation up --detach --no-deps platform </dev/null
  wait_behind_proxy exams

  # One that nobody reaches is waited for while the upgrade is killed.
  release_next platform 'ENV PROVATIA_PLATFORM_LISTEN_ADDRESS=127.0.0.1:8082'
  rm -rf "$work/backups"/*
  (trap '' INT; bounded "$BLOCK_TIMEOUT_SECONDS" operate upgrade) </dev/null &
  pid=$!
  wait_for 120 is_tried_out platform
  cut_off "$pid"
  release_next kernel 'CMD ["--version"]'
  earlier=$(installation ps --quiet platform </dev/null)
  rm -rf "$work/backups"/*
  fails "The new kernel did not become ready" upgrade
  # Killed once it had put that one in the place of the earlier, it leaves
  # nothing that answers.
  installed=$(images_running platform)
  docker tag "$installed" "$(image_of platform):earlier"
  installation build --quiet platform </dev/null
  bounded "$COMMAND_TIMEOUT_SECONDS" installation up --detach --no-deps platform </dev/null
  [ "$(installation ps --quiet platform </dev/null)" != "$earlier" ] || fail "the platform was not replaced"
  release_next kernel
  release_next platform 'CMD ["--version"]'
  rm -rf "$work/backups"/*
  fails "The new platform did not become ready" upgrade
  [ "$(images_running platform)" = "$installed" ] ||
    fail "an upgrade that failed after one that was killed does not go back to what served last"
  keeps_no_image
  ! is_tried_out platform || fail "the upgrade left the container in which it tried the new platform out"
  wait_behind_proxy kernel lti exams

  # Killed as it had stopped the earlier kernel, it leaves this one beside
  # that which has taken its place.
  release_next kernel
  serving=$(installation ps --quiet kernel </dev/null)
  installation build --quiet kernel </dev/null
  bounded "$COMMAND_TIMEOUT_SECONDS" installation up --detach --no-deps --no-recreate --scale kernel=2 kernel </dev/null
  started=$(installation ps --quiet kernel </dev/null | grep --invert-match "$serving")
  wait_for 30 installation exec --no-TTY proxy curl --silent --fail --output /dev/null \
    "http://${started:0:12}:8080/health/ready" </dev/null
  docker stop "$serving" >/dev/null
  release_next kernel 'CMD ["--version"]'
  fails_to_upgrade "The new kernel did not become ready" kernel lti-tool platform

  release_next kernel
  release_next lti-tool
  release_next platform
  rm -rf "$work/backups"/*
  # The platform's migration waits for a lock while the upgrade is killed.
  hold_migrations provatia_platform 120
  (trap '' INT; bounded "$BLOCK_TIMEOUT_SECONDS" operate upgrade) </dev/null &
  pid=$!
  wait_for 120 has_locks_on_migrations provatia_platform "NOT granted"
  cut_off "$pid"
  ask_database postgres "SELECT pg_terminate_backend(pid) FROM pg_stat_activity
    WHERE datname = 'provatia_platform' AND wait_event = 'PgSleep'" >/dev/null
  # The guide's command starts what is away with the release that its database
  # still fits, though the image of the next has its name, and leaves alone
  # what candidates write to.
  serving=$(instances)
  started=$(started_at postgres kernel proxy)
  # As the power fails while services are replaced.
  make_next kernel
  make_next platform
  bounded "$COMMAND_TIMEOUT_SECONDS" installation stop certificate lti-tool platform </dev/null
  exec 8<"$PROVATIA_INSTALLATION_DIRECTORY"
  flock --shared 8
  bounded "$COMMAND_TIMEOUT_SECONDS" follow "### When a service is away" 1 </dev/null
  exec 8<&-
  [ "$(instances)" = "$serving" ] || fail "the guide's command replaces a service, or leaves one away"
  [ -z "$(docker ps --all --quiet --filter name=-next)" ] || fail "the guide's command leaves a container that never ran"
  [ "$(started_at postgres kernel proxy)" = "$started" ] || fail "the guide's command interrupts a service that runs"
  wait_behind_proxy lti exams
  # Killed a little earlier, it leaves the kernel that it had stopped as well:
  # this one while it starts, where a lock on what it reads first holds it.
  serving=$(installation ps --quiet kernel </dev/null)
  hold_migrations provatia 10
  pid=$!
  bounded "$COMMAND_TIMEOUT_SECONDS" installation up --detach --no-deps --no-recreate --scale kernel=2 kernel </dev/null
  stopped=$(installation ps --quiet kernel </dev/null | grep --invert-match "$serving")
  docker stop "$stopped" >/dev/null
  [ "$(docker inspect --format '{{.State.ExitCode}}' "$stopped")" = 0 ] || fail "a kernel told to stop was killed"
  log=$(docker logs "$stopped" 2>&1)
  [[ $log == *'"message":"stopped"'* ]] || fail "a kernel told to stop does not say that it did: $log"
  [[ $log != *'"message":"listening"'* ]] || fail "the kernel was told to stop only once it had started"
  wait "$pid"
  release_next kernel
  # From a checkout at another path, which is deleted once it has served.
  (umask 077 && mkdir "$work/checkout" && cp -R installation scripts "$work/checkout/")
  earlier=$(installation ps --quiet postgres proxy </dev/null)
  rm -rf "$work/backups"/*
  PATH=$work/absent:$PATH bounded "$BLOCK_TIMEOUT_SECONDS" "$work/checkout/installation/installation.sh" upgrade </dev/null
  [ "$(installation ps --quiet postgres proxy </dev/null)" = "$earlier" ] ||
    fail "an upgrade from a checkout at another path replaced PostgreSQL or the proxy"
  opens_files_to_containers
  rm -r "$work/checkout"
  runs_newest kernel lti-tool platform
  keeps_no_image
  wait_behind_proxy kernel lti exams

  # As the checkout of the earlier release builds it.
  release_next platform
  bounded "$COMMAND_TIMEOUT_SECONDS" installation up --detach --no-deps --build lti-tool platform </dev/null
  runs_newest lti-tool platform
  wait_behind_proxy lti exams

  stop_candidates "the upgrade interrupted an attempt"

  # The candidates have ended, since an answer may be refused while PostgreSQL
  # starts.
  printf '  %s:\n    labels: {next: "%s"}\n' postgres "$releases" proxy "$releases" >>"$work/images.yaml"
  release_next platform
  # One that was killed once it had replaced the platform leaves the images of
  # the earlier release, and PostgreSQL as it was.
  for service in kernel lti-tool platform; do
    docker tag "$(image_of "$service")" "$(image_of "$service"):earlier"
  done
  installation build --quiet platform </dev/null
  bounded "$COMMAND_TIMEOUT_SECONDS" installation up --detach --no-deps platform </dev/null
  rm -rf "$work/backups"/*
  bounded "$BLOCK_TIMEOUT_SECONDS" operate upgrade </dev/null | tee "$work/printed"
  grep --quiet "PostgreSQL or the proxy was replaced too" "$work/printed" ||
    fail "the upgrade does not say that PostgreSQL was replaced"
  [[ $(started_at platform) < $(started_at postgres) ]] ||
    fail "PostgreSQL was away for as long as the platform took to stop"
  runs_newest kernel lti-tool platform
  keeps_no_image
  wait_behind_proxy kernel lti exams
  docker rm "$COMPOSE_PROJECT_NAME-left" >/dev/null
}
# Fails where PostgreSQL or a worker of nginx, each a user of its own, could not
# read what the script has copied for it.
opens_files_to_containers() {
  local closed
  closed=$(find "$proxied/containers" ! -perm -go=r -o -type d ! -perm -go=x)
  [ -z "$closed" ] || fail "only their owner can open $closed"
}
started_at() {
  installation ps --quiet "$@" </dev/null | xargs docker inspect --format '{{.State.StartedAt}}'
}
# The containers that run.
instances() {
  installation ps --quiet </dev/null | sort
}

# Makes the next container of a service that runs beside it, without starting
# it, as Compose does before it stops the one that runs.
make_next() {
  local labels
  mapfile -t labels < <(docker inspect \
    --format '{{range $name, $value := .Config.Labels}}--label={{$name}}={{$value}}{{"\n"}}{{end}}' \
    "$(installation ps --quiet "$1" </dev/null)" | grep com.docker.compose)
  docker create --name "$1-next" "${labels[@]}" "$(image_of "$1")" >/dev/null
}

# Holds in the background what every start and every migration reads first of
# a database, for the seconds given.
hold_migrations() {
  ask_database "$1" "BEGIN; LOCK TABLE _sqlx_migrations; SELECT pg_sleep($2)" >/dev/null 2>&1 &
  wait_for 10 has_locks_on_migrations "$1" "granted"
}

has_locks_on_migrations() {
  [ -n "$(ask_database "$1" "SELECT pid FROM pg_locks WHERE relation = '_sqlx_migrations'::regclass AND $2")" ]
}

# One command finds nothing wrong with the installation, and then each of the
# faults that it is given. The programs that tell of the machine, and of a log
# longer than this test, are stand-ins.
#
# services/operations#Installation that is well
# services/operations#Installation with faults
find_faults() {
  local fault found nobody=00000000-0000-0000-0000-000000000000
  mkdir "$work/well" "$work/unwell"
  stand_in "$work/well/timedatectl" yes
  stand_in "$work/well/df" " 90% /srv"
  found=$(PATH=$work/well:$PATH bounded "$BLOCK_TIMEOUT_SECONDS" operate check </dev/null 2>&1) && [ -z "$found" ] ||
    fail "the script finds a fault in an installation that is well: $found"

  stand_in "$work/unwell/timedatectl" no
  stand_in "$work/unwell/systemctl" failed
  stand_in "$work/unwell/df" " 91% /srv"
  # shellcheck disable=SC2016 # The shell of the script printed expands them.
  printf '#!/bin/sh\n[ "$2" != logs ] || exec echo %s\nexec "%s" "$@"\n' \
    "'{\"level\":\"warning\",\"message\":\"following the kernel failed\"}'" "$(command -v docker)" >"$work/unwell/docker"
  chmod +x "$work/unwell/docker"
  touch --date='27 hours ago' "$work/backups"/*
  # Of nobody's attempt, and claimed, so that no service takes them up.
  ask_database provatia "SET session_replication_role = replica; INSERT INTO attempt_deadlines
    VALUES ('$nobody', '$nobody', now() - interval '4 minutes', now() + interval '1 hour')" >/dev/null
  ask_database provatia_lti "SET session_replication_role = replica; INSERT INTO pending_scores
    (registration_id, deployment_id, line_item, subject, attempt_id, occurred_at, queued_at, claimed_until)
    VALUES (0, '', '', '', '$nobody', now(), now() - interval '2 hours', now() + interval '1 hour')" >/dev/null
  bounded "$COMMAND_TIMEOUT_SECONDS" installation stop platform </dev/null
  PATH=$work/unwell:$PATH fails "exams.$domain does not answer" check
  for fault in "no backup from the last 26 hours" "The nightly backup" "/srv is full to 91%" "No time server" \
    "not applied: 1" "for their learning platform: 1" "for 12 minutes: following the kernel failed"; do
    grep --quiet --fixed-strings "$fault" "$work/failure" ||
      fail "the script does not find that \"$fault\": $(<"$work/failure")"
  done
  ask_database provatia "DELETE FROM attempt_deadlines WHERE attempt_id = '$nobody'" >/dev/null
  ask_database provatia_lti "DELETE FROM pending_scores WHERE attempt_id = '$nobody'" >/dev/null
  bounded "$COMMAND_TIMEOUT_SECONDS" installation start platform </dev/null
  wait_behind_proxy exams
}
# Makes a program of the first argument that prints the second, whatever it is
# asked.
stand_in() {
  printf '#!/bin/sh\necho "%s"\n' "$2" >"$1"
  chmod +x "$1"
}

# While PostgreSQL does not answer, the proxy passes on the kernel's refusal.
#
# platform/operations#Refusal of a service that cannot reach its database
pause_database() {
  local answered
  bounded "$COMMAND_TIMEOUT_SECONDS" installation pause postgres </dev/null
  answered=$(through_proxy kernel /v1/content --header "Authorization: Bearer $credential" --output /dev/null \
    --write-out '%{http_code} %{content_type}')
  bounded "$COMMAND_TIMEOUT_SECONDS" installation unpause postgres </dev/null
  [ "$answered" = "503 application/problem+json" ] ||
    fail "the proxy passes on the kernel's refusal without its database as $answered"
}

# The container of a server of PostgreSQL: a is the installation's own, and b
# and c, its standbys, run beside it.
server() {
  if [ "$1" = a ]; then
    installation ps --all --quiet postgres </dev/null
  else
    echo "$COMPOSE_PROJECT_NAME-standby-$1"
  fi
}

# Runs, as the user postgres on the server of the first argument, the commands
# of a shell block of the guide: the heading and the number that follow.
on_server() {
  local container commands
  container=$(server "$1")
  commands=$(commands_of "$2" "$3") || return 1
  bounded "$COMMAND_TIMEOUT_SECONDS" docker exec --interactive --env address=postgres --env name="$1" \
    --env password="$(sed -n 's/^PROVATIA_POSTGRES_PASSWORD=//p' "$proxied/installation.env")" "$container" bash -euo pipefail <<<"$commands"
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
    waiting="### When answers wait for a standby" network="${COMPOSE_PROJECT_NAME}_default" \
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
#
# platform/operations#Assessment platform that is away
stop_services() {
  local name answered expected
  bounded "$COMMAND_TIMEOUT_SECONDS" installation stop kernel lti-tool platform </dev/null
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

# A build deletes an image that loses its only name to it in containerd's
# store, which a new Docker has, and not in the older one.
[[ $(docker info --format '{{.DriverStatus}}') == *io.containerd.snapshotter* ]] && store="containerd's" || store="the older"
echo "Docker $(docker version --format '{{.Server.Version}}') keeps its images in $store store"

install_services
# While the steps before its use wait for containers.
cargo build --locked --package provatia-test-learning-platform >"$work/compiled" 2>&1 &
compiling=$!
deliver_test
add_lti_tool
read_notices
renew_certificate
create_organisation
share_network
launch_learner
take_data_out
sign_administrator_in
cut_backup_off
restore_backup
stop_during_import
publish_services
exceed_bounds
upgrade_during_examination
find_faults
pause_database
lose_database_servers
stop_services
echo "the installation passed every step"
