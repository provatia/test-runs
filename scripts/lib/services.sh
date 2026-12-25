# What the shell scripts that start services of their own share, by sourcing
# this file: the secrets, a port, and an image for a service, a command and a
# condition given up once their seconds have passed, requests with the timeouts
# every request of the repository has, a credential's scopes, and a test
# delivered through a kernel.
# shellcheck shell=bash

# Prints 32 bytes of /dev/urandom as 64 hexadecimal digits.
secret() {
  od -An -N32 -tx1 /dev/urandom | tr -d ' \n'
}

# Prints 32 random bytes in base64, as a key the LTI tool or the assessment
# platform seals its secrets with.
sealing_key() {
  node --eval 'process.stdout.write(crypto.randomBytes(32).toString("base64"))'
}

# Exports the secrets that installation/compose.yaml requires, new on each run.
installation_secrets() {
  PROVATIA_POSTGRES_PASSWORD=$(secret)
  PROVATIA_KERNEL_DATABASE_PASSWORD=$(secret)
  PROVATIA_LTI_DATABASE_PASSWORD=$(secret)
  PROVATIA_PLATFORM_DATABASE_PASSWORD=$(secret)
  PROVATIA_LTI_SECRET_KEY=$(sealing_key)
  PROVATIA_PLATFORM_SECRET_KEY=$(sealing_key)
  export PROVATIA_POSTGRES_PASSWORD PROVATIA_KERNEL_DATABASE_PASSWORD PROVATIA_LTI_DATABASE_PASSWORD \
    PROVATIA_PLATFORM_DATABASE_PASSWORD PROVATIA_LTI_SECRET_KEY PROVATIA_PLATFORM_SECRET_KEY
}

# A port of 127.0.0.1 on which nothing listens, kept for the service that is
# started on it. It is asked for from the root of the repository.
free_port() {
  node --input-type=module --eval 'import { freePort } from "./tools/browser-testing/src/ports.ts"; console.log(await freePort());'
}

# Builds the release images of the services named, by the script's own
# `installation`, which runs Compose. The variables that Dockerfile takes,
# when they are set, say how it compiles them.
build_images() {
  bounded 3600 installation build --quiet --build-arg CARGO_PROFILE_RELEASE_LTO \
    --build-arg CARGO_PROFILE_RELEASE_CODEGEN_UNITS --build-arg CARGO_PROFILE_RELEASE_OPT_LEVEL "$@" </dev/null
}

# Runs its arguments from the second, with this shell's standard input,
# and stops them, with every process they started, once the first
# argument's seconds have passed. The watcher stops its own sleep when it
# is stopped, so that nothing it started outlives the command.
bounded() {
  local seconds=$1
  shift
  "$@" <&0 &
  local pid=$!
  (
    sleep "$seconds" &
    sleeper=$!
    trap 'kill "$sleeper" 2>/dev/null; exit 0' TERM
    if wait "$sleeper"; then
      echo "not within ${seconds} s: $*" >&2
      stop_tree "$pid"
    fi
  ) &
  local watcher=$!
  local status=0
  wait "$pid" || status=$?
  kill "$watcher" 2>/dev/null || true
  wait "$watcher" 2>/dev/null || true
  return "$status"
}

# Stops the process of the first argument and every process it started,
# each after those it started, so that none is left to its own.
stop_tree() {
  local child
  for child in $(pgrep -P "$1"); do
    stop_tree "$child"
  done
  kill "$1" 2>/dev/null || true
}

# Runs its arguments from the second until they succeed, every 0.2 s,
# failing once the first argument's seconds have passed.
wait_for() {
  local deadline=$((SECONDS + $1))
  shift
  until "$@"; do
    if ((SECONDS >= deadline)); then
      echo "not within the deadline: $*" >&2
      return 1
    fi
    sleep 0.2
  done
}

# Requests with the timeouts every request of the repository has.
api() {
  curl --silent --show-error --connect-timeout 10 --max-time 30 --fail-with-body "$@"
}

# A request with the same timeouts whose answer is discarded: its status alone
# tells whether a server is listening.
probe() {
  curl --silent --connect-timeout 10 --max-time 30 --output /dev/null "$@"
}

# Every scope that an API credential can have.
# shellcheck disable=SC2034 # The scripts that source this file pass them.
SCOPES=(content:read content:write deliveries:read deliveries:write attempts:read attempts:write events:read
  results:read results:score)

# Imports the package whose root is the first argument's directory into the
# tenant of the API credential of the third, through the kernel at the
# second, delivers its test at the path of the fifth, and prints the
# delivery's identifier. The package is zipped in the directory of the
# fourth.
deliver_package() {
  local root=$1 kernel=$2 credential=$3 work=$4 test_path=$5
  local archive
  archive="$work/$(basename "$root").zip"
  (cd "$root" && zip -q -r "$archive" .)
  local imported
  imported=$(api "$kernel/v1/packages" --header "Authorization: Bearer $credential" \
    --header "Content-Type: application/zip" --data-binary "@$archive")
  api --header "Authorization: Bearer $credential" "$kernel/v1/deliveries" \
    --json "$(jq --exit-status --arg path "$test_path" \
      '.tests[] | select(.path == $path) | { test: .id, test_version: .version }' <<<"$imported")" |
    jq --raw-output '.id'
}
