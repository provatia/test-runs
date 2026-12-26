# What the shell scripts that start services of their own share, by sourcing
# this file: the secrets, a port, and an image for a service, a command and a
# condition given up once their seconds have passed, the end of what a script
# started, requests with the timeouts every request of the repository has, a
# credential's scopes, and a test delivered through a kernel.
# shellcheck shell=bash

# Prints 32 bytes of /dev/urandom as 64 hexadecimal digits.
secret() {
  od -An -N32 -tx1 /dev/urandom | tr -d ' \n'
}

# Prints 32 random bytes in base64, as a key that a service seals its
# secrets with.
sealing_key() {
  head -c 32 /dev/urandom | base64
}

# A port of 127.0.0.1 on which nothing listens, kept for the service that is
# started on it. It is asked for from the root of the repository.
free_port() {
  node --input-type=module --eval 'import { freePort } from "./tools/browser-testing/src/ports.ts"; console.log(await freePort());'
}

# Builds the release images of the services named, or of every one, by the
# script's own `installation`, which runs Compose. The variables that
# Dockerfile takes, when they are set, say how it compiles them.
build_images() {
  installation build --quiet --build-arg CARGO_PROFILE_RELEASE_LTO \
    --build-arg CARGO_PROFILE_RELEASE_CODEGEN_UNITS --build-arg CARGO_PROFILE_RELEASE_OPT_LEVEL "$@"
}

# Runs its arguments from the second, with this shell's standard input,
# and stops them, with every process they started, once the first
# argument's seconds have passed. The watcher stops its own sleep when it
# is stopped, so that nothing it started outlives the command. To run it in
# the background, write `(trap '' INT; bounded ...) &`: after `&` alone, Ctrl-C
# ends a function in Bash 4.4 to 5.2, and what that had started goes on.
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
# each after those it started, so that none is left to its own. Each is held
# while its children are listed, since it may be starting others.
stop_tree() {
  local child
  kill -STOP "$1" 2>/dev/null || return 0
  for child in $(pgrep -P "$1"); do
    stop_tree "$child"
  done
  kill "$1" 2>/dev/null || true
  kill -CONT "$1" 2>/dev/null || true
}

# Stops every job of the script, the command it was waiting for included, with
# what each has started, and waits until the jobs have ended: what they had
# started may still be ending. A script calls it as it exits: told to stop, it
# ends alone, and Ctrl-C does not reach what it started in the background.
stop_started() {
  local started child
  started=$(jobs -p)
  for child in $started; do
    stop_tree "$child"
  done
  for child in $started; do
    wait "$child" 2>/dev/null || true
  done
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
