#!/usr/bin/env bash
# Prepares what the command needs, each part beside the others, and prints
# how long each took.
set -euo pipefail
run=$(dirname "$0")
logs=$(mktemp -d)
names=() processes=()

# Runs the arguments from the second beside what follows, as the part $1.
part() {
  local name=$1
  shift
  (
    begun=$SECONDS
    timeout 1200 "$@" > "$logs/$name" 2>&1
    echo "$name took $((SECONDS - begun)) s"
  ) &
  names+=("$name") processes+=($!)
}

if [ "$NPM" = true ]; then
  pnpm install --frozen-lockfile
  part build pnpm build
fi
if [ "$RUST" = true ]; then
  "$run/source-times.sh"
  part toolchain cargo --version
  part fonts crates/provatia-platform/fonts/fetch-fonts.sh
  part services docker compose --file local-services/compose.yaml up --detach --wait postgres seaweedfs
fi
# One part, since apt lets one program at a time install.
part packages "$run/packages.sh"

failed=
for place in "${!names[@]}"; do
  wait "${processes[$place]}" || { failed=1; echo "${names[$place]} failed:"; cat "$logs/${names[$place]}"; }
done
[ -z "$failed" ]
