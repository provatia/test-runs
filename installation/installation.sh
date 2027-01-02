#!/usr/bin/env bash
# Installs Provatia on one machine with the Compose files beside this script,
# and keeps it: customers, backups, upgrades, and what is wrong.
# docs/installing.md and docs/operating.md say what each command does, in which
# order, and why, for who has several machines and does it by hand.
#
# It ends with status 2 where it refused and changed nothing, and with 1
# where something failed.
set -euo pipefail

root=$(cd -P "$(dirname "$0")/.." && pwd)
# shellcheck source=SCRIPTDIR/../scripts/lib/services.sh
source "$root/scripts/lib/services.sh"

usage() {
  cat >&2 <<END
installation/installation.sh <command>
  install <domain> [<certificate directory>] installs what serves at exams.<domain>
  new-customer                               asks for an organisation, and creates it
  backup <directory>                         writes a backup into it
  restore <backup>                           installs with what a backup holds
  start                                      starts what is away, and nothing else
  upgrade                                    goes on to the release of this checkout
  add-lti-tool                               adds the tool for learning platforms
  check                                      prints what is wrong now, and else nothing
  compose <arguments>                        gives docker compose the installation
END
  exit 2
}

# Where the secrets, the certificate, and the way to the last backup are.
directory=${PROVATIA_INSTALLATION_DIRECTORY:-/etc/provatia}
settings=$directory/installation.env

# What takes back what a command has made so far, when it does not get to its
# end, however it ends.
undo=
at_exit() {
  local status=$?
  [ -z "$undo" ] || "$undo" || echo "That could not be taken back whole." >&2
  exit "$status"
}
trap at_exit EXIT

refuse() {
  echo "$1" >&2
  exit 2
}

fail() {
  echo "$1" >&2
  exit 1
}

# Prints where this machine lists the authorities that it trusts, to which an
# institution adds its own. The services trust the same.
authorities() {
  local list
  for list in "${SSL_CERT_FILE:-}" /etc/ssl/certs/ca-certificates.crt /etc/pki/tls/certs/ca-bundle.crt \
    /etc/ssl/ca-bundle.pem; do
    if [ -r "$list" ]; then
      echo "$list"
      return
    fi
  done
  return 1
}

# Takes in what the installation is made with. A file of the operator's own
# that adds to Compose's stands there, as COMPOSE_FILE=$COMPOSE_FILE:<path>.
read_settings() {
  # What an operator adds to the settings is secret too, with whatever mode an
  # editor or a copy gave the file.
  chmod 700 "$directory"
  # shellcheck disable=SC2034 # The next function exports it.
  COMPOSE_FILE=$root/installation/compose.yaml:$root/installation/compose.proxy.yaml
  # shellcheck disable=SC1090 # The file is the installation's.
  source "$settings"
  # The certificate's container writes as who owns the directory, and can
  # then read what is there.
  [ -d "$PROVATIA_CERTIFICATE_DIRECTORY" ] || mkdir -m 700 "$PROVATIA_CERTIFICATE_DIRECTORY"
  # shellcheck disable=SC2034 # The next function exports it.
  PROVATIA_CERTIFICATE_OWNER=$(stat -c %u:%g "$PROVATIA_CERTIFICATE_DIRECTORY")
  # shellcheck disable=SC2034 # The next function exports it.
  PROVATIA_AUTHORITIES=$(authorities) || true
  PROVATIA_CONTAINER_FILES=$directory/containers
}

# Compose finds the settings in its environment. No other program that this
# script starts does.
# shellcheck disable=SC2034 # The function exports it.
COMPOSE_PROGRESS=quiet
installation() (
  export "${!PROVATIA_@}" "${!COMPOSE_@}"
  docker compose "$@"
)

# Runs a command of a service's image.
run_image() {
  installation run --rm --no-deps --no-TTY "$@"
}

# Runs what the input holds in a database, as PostgreSQL's superuser.
query() {
  local database=$1
  shift
  installation exec --no-TTY postgres psql --username=postgres --dbname="$database" --quiet --tuples-only \
    --no-align --set=ON_ERROR_STOP=1 "$@"
}

# Whether the installation has what a profile of its Compose files adds:
# lti-tool, or certificate, which obtains its certificate and renews it.
has() {
  [[ ,${COMPOSE_PROFILES:-}, == *,$1,* ]]
}

# Holds the installation until this script has ended, however it ends: a
# backup of the night meets no upgrade. It holds the directory, since an
# editor puts another file in the place of the settings. What a command
# decides by is read after this, the settings too, since another may have
# changed it until then. With `--shared` it meets those alone that hold it
# whole, as all do but what starts a service and a backup that has begun.
lock() {
  exec 9<"$directory"
  flock --nonblock "${1:---exclusive}" 9 || refuse "Another command is at work on this installation. Nothing was changed."
  [ ! -r "$settings" ] || read_settings
}

# Prints why the certificate in a directory cannot serve the names given of
# the domain, and nothing where it can.
fault_of_certificate() {
  local from=$1 name said
  shift
  if [ ! -r "$from/fullchain.pem" ] || [ ! -r "$from/privkey.pem" ]; then
    echo "There is no fullchain.pem and privkey.pem to read in $from."
  elif [ "$(openssl x509 -in "$from/fullchain.pem" -noout -pubkey)" != \
    "$(openssl pkey -in "$from/privkey.pem" -passin pass: -pubout)" ]; then
    echo "The key in $from is not the certificate's."
  elif ! openssl x509 -in "$from/fullchain.pem" -noout -checkend 0 >/dev/null; then
    echo "The certificate in $from has expired."
  elif ! said=$(openssl verify -CAfile "$(authorities)" -untrusted "$from/fullchain.pem" "$from/fullchain.pem" 2>&1); then
    echo "This machine does not trust the certificate in $from: $(sed -n '/^error/ { s/.* lookup: *//p; q; }' <<<"$said")."
  elif [[ $(openssl x509 -in "$from/fullchain.pem" -noout -ext subjectAltName 2>&1) != *DNS:* ]]; then
    echo "The certificate in $from has no subject alternative name, and browsers read no other."
  else
    for name in "$@"; do
      [[ $(openssl x509 -in "$from/fullchain.pem" -noout -checkhost "$name.$PROVATIA_DOMAIN") == *"does match"* ]] ||
        echo "The certificate in $from does not cover $name.$PROVATIA_DOMAIN."
    done
  fi
}

check_certificate() {
  local fault
  fault=$(fault_of_certificate "$@")
  [ -z "$fault" ] || refuse "$fault Nothing was changed."
}

# Has the certificate's container obtain the certificate, by the arguments
# given to Compose, and says why where the authority issues none.
obtain_certificate() {
  local said
  echo "Obtaining the certificate."
  said=$(installation "$@" once </dev/null 2>&1) || {
    echo "$said" >&2
    return 1
  }
}

# The same where the proxy does not run, which passes the authority's
# question at port 80 on otherwise. Says too why what was issued cannot serve
# the names given of the domain.
obtain_first_certificate() {
  local fault
  obtain_certificate run --rm --no-deps --no-TTY --publish "0.0.0.0:${PROVATIA_HTTP_PORT:-80}:8080" certificate ||
    return 1
  fault=$(fault_of_certificate "$PROVATIA_CERTIFICATE_DIRECTORY" "$@")
  [ -z "$fault" ] || {
    echo "$fault" >&2
    return 1
  }
}

# Refuses a machine that lacks what this script gives its work to.
check_tools() {
  local tool
  for tool in docker curl openssl flock ss; do
    command -v "$tool" >/dev/null || refuse "$(id -un) has no $tool to run. Nothing was changed."
  done
  authorities >/dev/null ||
    refuse "This machine has no list of the authorities it trusts, which the package ca-certificates holds. Nothing was changed."
  { docker compose version && docker info; } >/dev/null ||
    refuse "Docker with Compose does not answer. Nothing was changed."
}

# Refuses a machine where something else listens at a public port, if only at
# one address: the proxy takes the port at every address of IPv4. Root alone is
# told of another's program which it is.
check_ports() {
  local port at program
  for port in "${PROVATIA_HTTPS_PORT:-443}" "${PROVATIA_HTTP_PORT:-80}"; do
    # The address and, as `users:(("nginx",pid=7,fd=6))`, who listens there.
    read -r at program < <(ss --no-header --listening --tcp --numeric --processes "sport = :$port" |
      awk '$4 !~ /^\[/ { split($6, held, "\""); print $4, held[2]; exit }') || continue
    refuse "${program:-Something else} listens at $at. Nothing was changed."
  done
}

# Whether Docker holds volumes of the installation. When it does not say, the
# script ends: who took that for none would delete them.
has_volumes() {
  local held
  held=$(docker volume ls --quiet \
    --filter "label=com.docker.compose.project=${COMPOSE_PROJECT_NAME:-provatia-installation}") ||
    fail "Docker does not say which volumes it holds. Nothing was changed."
  [ -n "$held" ]
}

# Builds the images of the services named, or of every one.
build() {
  echo "Building the images, which takes 4 processors half an hour."
  build_images "$@" </dev/null
}

# Brings the databases to the release of the images.
migrate() {
  local service
  for service in "$@"; do
    run_image "$service" migrate </dev/null >/dev/null || return 1
  done
}

# Waits until a service answers at its public address, asked with the options
# of curl after it.
answers() {
  local url=${1%/}
  shift
  wait_for 60 probe --fail "$@" "$url/health/ready" 2>/dev/null
}

# The same of this machine, whichever its name leads to: a backup is restored
# for practice beside the installation that goes on.
answers_here() {
  answers "$1" --connect-to ":443:127.0.0.1:${PROVATIA_HTTPS_PORT:-443}"
}

# Waits until browsers reach the installation.
wait_until_reached() {
  local url
  for url in "$PROVATIA_KERNEL_PUBLIC_URL" "${PROVATIA_PLATFORM_PUBLIC_URL%/}"; do
    answers "$url" ||
      fail "The services are started, but $url does not answer from this machine. See that its name leads here, and that nothing keeps ports 80 and 443 closed."
  done
}

remove_volumes() {
  installation down --volumes
}

remove_installation() {
  remove_volumes && rm "$settings" && rm -rf "$PROVATIA_CONTAINER_FILES"
}

# Copies what PostgreSQL and the proxy read to where their containers find it.
# A container that names the checkout is replaced from a checkout at another
# path, and does not start again once the one it names is deleted. The proxy
# holds its directory, and is given each file of it anew. PostgreSQL and the
# workers of nginx read them as users of their own, to whom a checkout or a
# copy of the settings that was made with a umask of 077 is closed.
copy_files() {
  mkdir -p "$PROVATIA_CONTAINER_FILES" &&
    cp --recursive --remove-destination "$root/installation/create-databases.sh" "$root/installation/proxy" \
      "$PROVATIA_CONTAINER_FILES/" &&
    chmod --recursive u=rwX,go=rX "$PROVATIA_CONTAINER_FILES"
}

install_provatia() {
  (($# == 1 || $# == 2)) || usage
  PROVATIA_DOMAIN=$1
  check_tools
  mkdir -p "$directory"
  lock
  [ ! -e "$settings" ] || refuse "There is an installation already, with its secrets in $settings. Nothing was changed."
  check_ports
  (($# == 1)) || check_certificate "$2" kernel exams
  ! has_volumes ||
    refuse "Docker holds the volumes of an installation whose secrets are not in $settings. Nothing was changed."

  (umask 077 && cat >"$settings") <<END
# What this installation is made with, read as a shell reads it by
# installation/installation.sh. Whoever reads it reads everything.
PROVATIA_DOMAIN=$PROVATIA_DOMAIN
PROVATIA_CERTIFICATE_DIRECTORY=$(printf %q "$directory")/certificates
PROVATIA_KERNEL_PUBLIC_URL=https://kernel.$PROVATIA_DOMAIN
PROVATIA_PLATFORM_PUBLIC_URL=https://exams.$PROVATIA_DOMAIN/
PROVATIA_POSTGRES_PASSWORD=$(secret)
PROVATIA_KERNEL_DATABASE_PASSWORD=$(secret)
PROVATIA_PLATFORM_DATABASE_PASSWORD=$(secret)
PROVATIA_PLATFORM_SECRET_KEY=$(sealing_key)
COMPOSE_PROFILES=$( (($# == 2)) || echo certificate)
END
  undo=remove_installation
  read_settings
  copy_files
  if has certificate; then
    obtain_first_certificate kernel exams ||
      fail "No certificate was issued that can serve, for the reason above. Nothing is left of the installation."
  elif ! [ "$2" -ef "$PROVATIA_CERTIFICATE_DIRECTORY" ]; then
    # The files themselves, in place of the links that certbot leaves.
    cp --remove-destination "$2/fullchain.pem" "$2/privkey.pem" "$PROVATIA_CERTIFICATE_DIRECTORY/"
  fi
  build || fail "The images were not built. Nothing is left of the installation."
  { installation up --detach --wait postgres && migrate kernel platform && installation up --detach; } ||
    fail "The services did not start. Nothing is left of the installation."
  undo=
  wait_until_reached
  echo "The services are built and started. ${PROVATIA_PLATFORM_PUBLIC_URL%/} answers."
  echo "The secrets are in $directory, which you alone can open. Keep a copy of it away from this machine and from the backups: without it, no backup can be used."
  echo "Next: installation/installation.sh new-customer"
}

# What new-customer has made so far, and what it is at.
tenant=
organization=
step=
remove_customer() {
  if [ -n "$organization" ]; then
    run_image platform organization remove --organization "$organization" </dev/null >/dev/null || return 1
  fi
  if [ -n "$tenant" ]; then
    run_image kernel tenant delete --tenant "$tenant" </dev/null >/dev/null 2>&1 || return 1
  fi
  echo "$step was not created, for the reason above. Nothing was changed." >&2
}

# The administrator comes last, since only then an email address in use is
# refused, and a refusal ends with the status of the service's command.
new_customer() {
  local name taken administrator address credential link
  read -r -p "Name of the organisation: " name
  read -r -p "Name of its first administrator: " administrator
  read -r -p "Their email address: " address
  lock
  taken=$(query provatia_platform --set=name="$name" \
    <<<"SELECT name FROM organization_directory WHERE lower(name) = lower(:'name')")
  [ -z "$taken" ] ||
    refuse "There is an organisation of this name already. Nothing was changed. Its administrators invite others themselves, under Settings."
  undo=remove_customer
  step="The organisation's tenant"
  tenant=$(run_image kernel tenant create --name "$name" </dev/null)
  step="The organisation's API credential"
  credential=$(run_image kernel credential issue --tenant "$tenant" "${SCOPES[@]/#/--scope=}" </dev/null)
  step="The organisation"
  organization=$(run_image platform organization create --name "$name" <<<"$credential")
  step="The administrator"
  link=$(run_image platform staff create-administrator --organization "$organization" --email-address "$address" \
    --display-name "$administrator" </dev/null)
  undo=
  echo "$name is ready. Send $administrator this link to choose a password with. It works once, within 72 hours:"
  echo "$link"
}

minute() {
  date +%Y-%m-%dT%H%M
}

size() {
  wc -c <"$1" | awk '{
    split("kB MB GB TB", unit, " ")
    size = $1 / 1000
    for (i = 1; size >= 1000 && i < 4; i++) size /= 1000
    printf(size < 10 ? "%.1f %s" : "%.0f %s", size, unit[i])
  }'
}

unfinished=
remove_unfinished() {
  rm -rf "$unfinished"
}

# Writes a backup into a directory, and sets `backup` to its path. It is
# named by the minute as of which the databases stand, once it is whole and
# on the disk; what a backup that was cut off left goes first.
write_backup() {
  local into=$1
  rm -rf "$into"/*.unfinished
  while [ -e "$into/$(minute)" ]; do
    sleep 1
  done
  unfinished=$into/$(minute).unfinished
  undo=remove_unfinished
  # Which nobody else can open, since it holds what candidates answered.
  mkdir -m 700 "$unfinished"
  installation exec --no-TTY postgres pg_basebackup --username=postgres --pgdata=- --format=tar --wal-method=fetch \
    --checkpoint=fast --compress=gzip </dev/null >"$unfinished/databases.tar.gz" || return 1
  backup=$into/$(minute)
  installation cp kernel:/var/lib/provatia/. - </dev/null >"$unfinished/objects.tar" || return 1
  installation cp kernel:/var/lib/provatia/installations - </dev/null >"$unfinished/installation.tar" || return 1
  sync "$unfinished"/* || return 1
  mv "$unfinished" "$backup" || return 1
  undo=
  # Where an upgrade writes the next one. No link, by which a copy of the
  # settings could take the backups along.
  echo "$into" >"$directory/backups"
}

back_up() {
  local into
  (($# == 1)) || usage
  into=$(cd "$1" 2>/dev/null && pwd) || refuse "There is no directory $1. Nothing was changed."
  lock
  flock --shared 9
  write_backup "$into" || fail "No backup was written."
  echo "Written to $backup: the databases as they stood at ${backup: -4:2}:${backup: -2}, $(size "$backup/databases.tar.gz"), and the files, $(size "$backup/objects.tar")."
  echo "Copy it to another machine. The secrets are not in it."
}

# The tenants of the kernel, a name on each line.
tenants() {
  installation up --detach --wait --no-recreate postgres || return 1
  query provatia <<'SQL'
SELECT to_regclass('tenants') IS NOT NULL AS is_migrated \gset
\if :is_migrated
SELECT name FROM tenants ORDER BY created_at;
\endif
SQL
}

# The lines of the input as a sentence lists them.
listed() {
  awk '{ name[NR] = $0 }
    END { for (i = 1; i <= NR; i++) printf "%s%s", name[i], (i == NR ? "" : i == NR - 1 ? " and " : ", ") }'
}

# Gives the LTI tool its role and its database, where they are not there yet.
create_lti_database() {
  query postgres <<SQL
SELECT 'CREATE ROLE provatia_lti LOGIN CREATEROLE'
WHERE NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'provatia_lti') \gexec
ALTER ROLE provatia_lti PASSWORD '$PROVATIA_LTI_DATABASE_PASSWORD';
SELECT 'CREATE DATABASE provatia_lti OWNER provatia_lti'
WHERE NOT EXISTS (SELECT FROM pg_database WHERE datname = 'provatia_lti') \gexec
REVOKE ALL ON DATABASE provatia_lti FROM PUBLIC;
SQL
}

# Puts what a backup holds into volumes that are new. The positions of the
# events and the versions of the attempts go on beyond those that clients and
# pages may have read, and no closed examination and no photo is deleted within
# 7 days. What names the installation comes last, once every file is on the
# disk: the kernel does not start without it, so that nothing is served of a
# restoration that was cut off.
put_back() {
  run_image postgres tar --extract --gzip --directory=/var/lib/postgresql/data <"$1/databases.tar.gz" &&
    run_image postgres pg_verifybackup --quiet /var/lib/postgresql/data </dev/null &&
    installation up --detach --wait postgres &&
    query postgres >/dev/null <<'SQL' &&
\connect provatia
SELECT setval('events_sequence_seq', last_value + 4294967296) FROM events_sequence_seq;
UPDATE attempts SET version = version + 1000000 WHERE state <> 'completed';
\connect provatia_platform
SELECT setval('events_sequence_seq', last_value + 4294967296) FROM events_sequence_seq;
UPDATE organizations SET examination_retention_set_at = now() WHERE examination_retention_set_at IS NOT NULL;
UPDATE candidate_photos SET due_at = greatest(due_at, now() + interval '7 days');
SQL
    installation create kernel &&
    run_image postgres tar --delete --file=- ./installations <"$1/objects.tar" |
    installation cp --archive - kernel:/var/lib/provatia &&
    sync &&
    installation cp --archive - kernel:/var/lib/provatia <"$1/installation.tar"
}

restore() {
  local from held year month day time name services=(kernel platform) names=(kernel exams)
  (($# == 1)) || usage
  from=$(cd "$1" 2>/dev/null && pwd) || refuse "There is no backup $1. Nothing was changed."
  [[ $(basename "$from") =~ ^([0-9]{4})-([0-9]{2})-([0-9]{2})T([0-9]{2})([0-9]{2})$ ]] ||
    refuse "$from is no whole backup, which has the name of its time, such as 2027-01-11T0215. Nothing was changed."
  year=${BASH_REMATCH[1]} day=$((10#${BASH_REMATCH[3]})) time=${BASH_REMATCH[4]}:${BASH_REMATCH[5]}
  month=$(cut -d ' ' -f "$((10#${BASH_REMATCH[2]}))" \
    <<<"January February March April May June July August September October November December")
  for name in databases.tar.gz objects.tar installation.tar; do
    [ -s "$from/$name" ] ||
      refuse "$from is no whole backup: it lacks $name. Nothing was changed."
  done
  check_tools
  lock
  ! has lti-tool || services+=(lti-tool) names+=(lti)
  has certificate || check_certificate "$PROVATIA_CERTIFICATE_DIRECTORY" "${names[@]}"
  if has_volumes; then
    held=$(tenants) ||
      fail "The databases on this machine do not start, and may hold organisations. Nothing was changed. This deletes them: installation/installation.sh compose down --volumes"
    [ -z "$held" ] ||
      refuse "This installation holds the organisations $(listed <<<"$held"). Nothing was changed: a backup is restored where there is none."
  else
    check_ports
  fi

  copy_files
  undo=remove_volumes
  remove_volumes
  # One that was copied here serves where the names lead to another machine.
  [ -z "$(fault_of_certificate "$PROVATIA_CERTIFICATE_DIRECTORY" "${names[@]}")" ] ||
    obtain_first_certificate "${names[@]}" ||
    fail "No certificate was issued that can serve, for the reason above. Nothing is restored."
  build || fail "The images were not built. Nothing is restored."
  # A backup from before the LTI tool was added has no database of it.
  { put_back "$from" && { ! has lti-tool || create_lti_database; } && migrate "${services[@]}"; } ||
    fail "The backup was not restored. Nothing of it is left here."
  undo=
  echo "The databases and the files are as they stood on $day $month $year at $time."
  echo "Whatever was ended since is back: examinations that were closed, attempts that were stopped, organisations, credentials, and sign-ins. Before you start the services, end again what you ended, and tell the administrators of each organisation what they end first: docs/operating.md#what-was-ended-since-a-backup."
  read -r -p "Press Enter to start the services: " ||
    fail "The services are not started. This starts them: installation/installation.sh start"
  installation up --detach
  for name in "${names[@]}"; do
    answers_here "https://$name.$PROVATIA_DOMAIN" ||
      fail "The services are started, but $name.$PROVATIA_DOMAIN does not answer on this machine."
  done
  echo "The services answer on this machine. Browsers reach them once the names of $PROVATIA_DOMAIN lead here."
}

# What an upgrade goes back to: the containers of the kernel that run, and for
# each service the image that served last and the name that the build of the
# next gives away.
kernels=
kernel_image=
others=(platform)
other_images=
# Where the proxy finds these two, and what the name of a container begins with
# in which their new release is tried out.
declare -A address=([platform]=platform:8082 [lti-tool]=lti-tool:8081)
tried=${COMPOSE_PROJECT_NAME:-provatia-installation}-tried-
# Prints the containers of a service that run, or with --all every one.
# `compose ps` names those of `compose run` too, of which one that was cut off
# may stand there for as long as nobody removes it.
containers_of() {
  docker ps --quiet --no-trunc "${@:1:$#-1}" --filter "label=com.docker.compose.service=${*: -1}" \
    --filter "label=com.docker.compose.project=${COMPOSE_PROJECT_NAME:-provatia-installation}" \
    --filter label=com.docker.compose.oneoff=False
}
# Prints both of the containers that `containers_of` lists with the arguments,
# of the one made first: an upgrade that was cut off may have left the next
# beside it.
image_of() {
  local containers
  containers=$(containers_of "$@")
  [ -n "$containers" ] || refuse "The service ${*: -1} has no container. Nothing was changed. First: installation/installation.sh start"
  xargs docker inspect --format '{{.Created}} {{.Image}} {{.Config.Image}}' <<<"$containers" | sort |
    sed -n '1s/^[^ ]* //p'
}
# The same of the platform or the LTI tool.
# Where nothing answers there, and an upgrade that was cut off has left an
# image by its second name, that one served last.
image_at() {
  local image name
  image=$(image_of --all "$1") || exit
  name=${image#* }
  if ! is_ready "${address[$1]}" 2>/dev/null && docker image inspect "$name:earlier" >/dev/null 2>&1; then
    image="$name:earlier $name"
  fi
  echo "$image"
}
name_again() {
  xargs -n 2 docker tag <<<"$1"
}

# Gives those images a second name until the upgrade is through, or has gone
# back: Docker deletes one whose only name a build gives away, while its
# container still runs.
keep_images() {
  local image name
  while read -r image name; do
    docker tag "$image" "$name:earlier" || return 1
  done <<<"$kernel_image"$'\n'"$other_images"
}
# Takes the second name from the images given as `image_of` prints them. Docker
# refuses it, in words that read as a fault, where the container still runs the
# image, as one does whose image the upgrade did not change.
forget_images() {
  local name
  while read -r _ name; do
    docker image rm "$name:earlier" >/dev/null 2>&1 || true
  done <<<"$1"
}

# Removes the kernel's containers but those that ran as the upgrade began: a
# new one that failed, and one that an upgrade had stopped when it was cut
# off, which Compose would start again where a new one is due.
remove_other_kernels() {
  local container
  for container in $(containers_of --all kernel); do
    grep --quiet "$container" <<<"$kernels" || docker rm --force "$container" >/dev/null || return 1
  done
}

# An image known by its second name alone keeps it, for the next upgrade: what
# an earlier one had put in its place is still there.
keep_earlier() {
  remove_other_kernels && name_again "$kernel_image"$'\n'"$other_images" &&
    forget_images "$(grep --invert-match ':earlier ' <<<"$kernel_image"$'\n'"$other_images")" &&
    echo "What served before the command still serves." >&2
}

# Has the proxy find the containers that have taken the place of others, once
# it runs.
find_services() {
  wait_for 30 installation exec --no-TTY proxy nginx -s reload </dev/null 2>/dev/null
}

# The databases stay migrated, which the earlier release serves too. A service
# whose earlier container still serves is left alone. Any other is started with
# the settings and the Compose files of now, as the new one was, and may fail
# for the same reason.
start_earlier() {
  local service gone=() failing=()
  remove_tried
  name_again "$other_images" || return
  for service in "${others[@]}"; do
    serves_still "$service" || gone+=("$service")
  done
  if ((${#gone[@]} > 0)); then
    installation up --detach --no-deps "${gone[@]}" && find_services || return
  fi
  forget_images "$kernel_image"$'\n'"$other_images"
  for service in "${gone[@]}"; do
    becomes_ready_or_says "$service" "$(containers_of --all "$service")" || failing+=("$service")
  done
  if ((${#failing[@]} > 0)); then
    echo "The kernel is of the new release. Of the earlier one this does not become ready either, for the reason in its log above: $(printf '%s\n' "${failing[@]}" | listed). It was started with $settings and with installation/compose.yaml of this checkout: mend what the log names, and give the command again." >&2
    return 1
  fi
  echo "The kernel is of the new release. Beside it the earlier one serves: $(printf '%s\n' "${others[@]}" | listed)." >&2
}
# Whether a service runs of the image that served last, and is ready.
serves_still() {
  local container
  container=$(containers_of "$1")
  [ -n "$container" ] && is_ready "${address[$1]}" &&
    grep --quiet "^$(docker inspect --format '{{.Image}}' "$container") " <<<"$other_images"
}

# Whether a service of the installation is ready, asked at its container: the
# name of a stopped one is asked of the machine's DNS, which may not answer.
is_ready() {
  installation exec --no-TTY proxy curl --silent --fail --max-time 3 --output /dev/null "http://$1/health/ready" </dev/null
}

# Whether the container of the second argument becomes ready at the address of
# the third within the seconds of the first. One that has ended five times, or
# that Docker does not start again, will not.
becomes_ready() {
  wait_for "$1" is_ready_or_ends "$2" "$3" 2>/dev/null && is_ready "$3"
}
is_ready_or_ends() {
  is_ready "$2" || [[ $(docker inspect --format '{{.State.Status}} {{.RestartCount}}' "$1") =~ ^exited|\ ([5-9]|..+)$ ]]
}

# Whether the container of the second argument, of the platform or the LTI
# tool, becomes ready. The end of its log is printed where it does not.
becomes_ready_or_says() {
  becomes_ready 60 "$2" "${2:0:12}:${address[$1]#*:}" || {
    docker logs --tail 20 "$2" >&2
    return 1
  }
}

# Removes the containers in which an upgrade that was cut off tried out a
# release.
remove_tried() {
  docker rm --force "$tried"{platform,lti-tool} >/dev/null 2>&1 || true
}

# Whether the new release of the platform or the LTI tool becomes ready, with
# the settings and the Compose files of now, in a container that the proxy does
# not know of. The earlier one serves meanwhile, so that whatever keeps the new
# one from it takes nothing away.
try_out() {
  local container status=0
  container=$(installation run --detach --no-deps --name "$tried$1" "$1" </dev/null) || return
  becomes_ready_or_says "$1" "$container" || status=1
  docker stop "$container" >/dev/null && docker rm "$container" >/dev/null || return
  return "$status"
}

upgrade_kernel() {
  local new
  remove_other_kernels
  migrate kernel || fail "The kernel's database was not migrated."
  installation up --detach --no-deps --no-recreate --scale "kernel=$(($(wc -l <<<"$kernels") + 1))" kernel ||
    fail "The new kernel was not started."
  new=$(containers_of --all kernel | grep --invert-match --fixed-strings "$kernels")
  becomes_ready 30 "$new" "${new:0:12}:8080" || {
    docker logs --tail 20 "$new" >&2
    fail "The new kernel did not become ready, for the reason in its log above. It is removed."
  }
  # The proxy asks every 3 seconds for the kernels' addresses. The earlier one
  # serves on for 10, these 5 and as many after it is told to stop, so that a
  # question or two may be lost.
  sleep 5
  undo=
  xargs docker stop <<<"$kernels" >/dev/null
  xargs docker rm <<<"$kernels" >/dev/null
  echo "The kernel: the new release started beside the old one, then the old one stopped. No attempt was interrupted."
}

# PostgreSQL and the proxy, which a release may change, are replaced last and by
# themselves: Compose stops all that it replaces before it starts any of it, and
# a platform may take 30 s to stop.
upgrade_others() {
  local service began before
  undo=start_earlier
  migrate "${others[@]}" || fail "A database was not migrated."
  for service in "${others[@]}"; do
    try_out "$service" || fail "The new $service did not become ready, for the reason in its log above."
  done
  began=$SECONDS
  installation up --detach --no-deps "${others[@]}"
  find_services || fail "The proxy does not run."
  for service in "${others[@]}"; do
    becomes_ready_or_says "$service" "$(containers_of --all "$service")" ||
      fail "The new $service did not become ready, for the reason in its log above."
  done
  undo=
  echo "The platform: away for at most $((SECONDS - began)) s. Attempts went on meanwhile."

  copy_files
  before=$(installation ps --quiet postgres proxy | sort)
  began=$SECONDS
  { installation up --detach && find_services; } ||
    fail "PostgreSQL or the proxy did not start, for the reason above, and nothing is answered until both run. End its cause, and give: installation/installation.sh compose up --detach"
  [ "$(installation ps --quiet postgres proxy | sort)" = "$before" ] ||
    echo "PostgreSQL or the proxy was replaced too: answers waited for at most $((SECONDS - began)) s."
}

upgrade() {
  local into url=${PROVATIA_PLATFORM_PUBLIC_URL%/}
  lock
  into=$(cat "$directory/backups" 2>/dev/null) && [ -d "$into" ] ||
    refuse "An upgrade writes a backup beside the last one, and there is none. Nothing was changed. First: installation/installation.sh backup <directory>"
  kernels=$(containers_of kernel)
  [ -n "$kernels" ] || refuse "The kernel does not run. Nothing was changed."
  kernel_image=$(image_of kernel)
  other_images=$(image_at platform)
  if has lti-tool; then
    others+=(lti-tool)
    other_images+=$'\n'$(image_at lti-tool)
  fi

  write_backup "$into" || fail "No backup was written, and nothing was changed."
  echo "Backup written to $backup."
  remove_tried
  keep_images ||
    fail "Docker holds no image any more of what serves, to which a failed upgrade goes back. Nothing was changed. First, in the checkout of the release that serves, which starts every service anew and answers nothing meanwhile: installation/installation.sh compose up --detach --build --force-recreate"
  undo=keep_earlier
  build || fail "The new release was not built."
  upgrade_kernel
  upgrade_others
  forget_images "$kernel_image"$'\n'"$other_images"
  answers_here "$url" || fail "The new release is started, but $url does not answer on this machine."
  echo "$url answers with the new release."
}

# Prints the containers that stand beside another of their service and do not
# run: what an upgrade that was cut off had stopped, or made and not started.
# Where none of a service runs, the one that served last is not among them.
idle_containers() {
  docker ps --all --filter "label=com.docker.compose.project=${COMPOSE_PROJECT_NAME:-provatia-installation}" \
    --filter label=com.docker.compose.oneoff=False --format '{{.State}} {{.Label "com.docker.compose.service"}} {{.ID}}' |
    awk '{ print ($1 == "created" ? 2 : $1 == "exited" ? 1 : 0), $2, $3 }' | sort | awk 'stands[$2]++ && $1 { print $3 }'
}

# Starts what is away with the release and the settings that it had. Of two
# containers of a service Compose would keep the newer, and stop the one that
# runs for it.
start() {
  local idle
  lock --shared
  remove_tried
  idle=$(idle_containers)
  [ -z "$idle" ] || xargs docker rm <<<"$idle" >/dev/null
  installation up --detach --no-recreate || fail "Not every service started, for the reason above."
}

# Each step can be given again, so that a run which was cut off is made whole
# by the next: the tool counts as added once its profile is in the settings.
add_lti_tool() {
  local url profiles services=(lti-tool)
  lock
  ! has lti-tool || refuse "This installation has the LTI tool already. Nothing was changed."
  profiles=${COMPOSE_PROFILES:+$COMPOSE_PROFILES,}lti-tool
  if has certificate; then
    obtain_certificate exec --no-TTY --env COMPOSE_PROFILES="$profiles" certificate /etc/nginx/certificate.sh ||
      fail "No certificate was issued for lti.$PROVATIA_DOMAIN, for the reason above. The installation goes on without the LTI tool."
    # Started anew it asks for this name too, which it would drop otherwise.
    services+=(certificate)
  else
    check_certificate "$PROVATIA_CERTIFICATE_DIRECTORY" lti
  fi
  if [ -z "${PROVATIA_LTI_SECRET_KEY:-}" ]; then
    cat >>"$settings" <<END
PROVATIA_LTI_PUBLIC_URL=https://lti.$PROVATIA_DOMAIN/
PROVATIA_LTI_DATABASE_PASSWORD=$(secret)
PROVATIA_LTI_SECRET_KEY=$(sealing_key)
END
    read_settings
  fi
  COMPOSE_PROFILES=$profiles
  build lti-tool || fail "The images were not built. The installation goes on without the LTI tool."
  { create_lti_database && migrate lti-tool && installation up --detach --no-deps "${services[@]}" && find_services; } ||
    fail "The LTI tool did not start. The installation goes on without it."
  url=${PROVATIA_LTI_PUBLIC_URL%/}
  answers "$url" || fail "The LTI tool is started, but $url does not answer from this machine."
  echo "COMPOSE_PROFILES=$profiles" >>"$settings"
  echo "The LTI tool is started. A learning platform registers it with what $url/configuration holds."
  echo "Two of its secrets are in $settings now: renew the copy that you keep."
}

# The failures that the log tells of in the time given to Compose.
failures() {
  installation logs --no-color --no-log-prefix "$@" |
    sed -nE 's/.*"level":"(warning|error)".*"message":"([^"]*)".*/\2/p' | sort --unique
}

# Prints what is wrong now, a line each. docs/operating.md, "What to watch",
# says why at these bounds.
faults() {
  local url fault backups urls=("$PROVATIA_PLATFORM_PUBLIC_URL" "$PROVATIA_KERNEL_PUBLIC_URL") names=(exams kernel)
  if has lti-tool; then
    urls+=("$PROVATIA_LTI_PUBLIC_URL")
    names+=(lti)
  fi
  for url in "${urls[@]}"; do
    answers "$url" || echo "${url%/} does not answer." &
  done
  wait
  fault=$(fault_of_certificate "$PROVATIA_CERTIFICATE_DIRECTORY" "${names[@]}")
  if [ -n "$fault" ]; then
    echo "$fault"
  elif ! openssl x509 -in "$PROVATIA_CERTIFICATE_DIRECTORY/fullchain.pem" -noout -checkend 864000 >/dev/null; then
    echo "The certificate in $PROVATIA_CERTIFICATE_DIRECTORY ends within 10 days."
  fi
  backups=$(cat "$directory/backups" 2>/dev/null) || true
  [ -n "$(find "$backups" -maxdepth 1 -name '????-??-??T????' -mmin -1560 2>/dev/null)" ] ||
    echo "There is no backup from the last 26 hours."
  ! systemctl is-failed --quiet provatia-backup 2>/dev/null ||
    echo "The nightly backup, or its copy to another machine, failed: journalctl --unit provatia-backup"
  df --output=pcent,target "$(docker info --format '{{.DockerRootDir}}')" "$backups" 2>/dev/null |
    awk '$1 + 0 > 90 && !told[$2]++ { print "The disk at " $2 " is full to " $1 "." }'
  [ "$(timedatectl show --property=NTPSynchronized --value 2>/dev/null)" != no ] ||
    echo "No time server sets the clock of this machine."
  query provatia <<<"SELECT 'Attempts whose deadline passed 3 minutes ago and is not applied: ' || overdue
    FROM provatia_attempts_overdue(now() - interval '3 minutes') AS overdue WHERE overdue > 0"
  ! has lti-tool || query provatia_lti <<<"SELECT 'Scores that have waited an hour for their learning platform: ' || count(*)
    FROM pending_scores WHERE queued_at < now() - interval '1 hour' HAVING count(*) > 0"
  comm -12 <(failures --since 18m --until 12m) <(failures --since 6m) | sed 's/^/The log has said for 12 minutes: /'
}

check() {
  ! { faults || true; } 2>&1 | grep . >&2 || fail "What to do: docs/operating.md, \"What to watch\"."
}

(($# > 0)) || usage
command=$1
shift
case $command in
install) install_provatia "$@" ;;
new-customer | backup | restore | start | upgrade | add-lti-tool | check | compose)
  [ -r "$settings" ] ||
    refuse "There is no installation to read in $settings. Nothing was changed. On a new machine, put the copy of its secrets there."
  read_settings
  case $command in
  new-customer) new_customer ;;
  backup) back_up "$@" ;;
  restore) restore "$@" ;;
  start) start ;;
  upgrade) upgrade ;;
  add-lti-tool) add_lti_tool ;;
  check) check ;;
  compose)
    unset COMPOSE_PROGRESS
    installation "$@"
    ;;
  esac
  ;;
*) usage ;;
esac
