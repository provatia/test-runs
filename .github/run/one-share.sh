#!/usr/bin/env bash
# Runs the tests of the program $1 that fall to this shard: every SHARDS-th
# of those the other arguments choose. Cargo starts each test program by it.
set -euo pipefail
program=$1
shift
# Anything else than a test program, as one of `cargo run` or a documentation
# test, runs whole.
[[ $program == */target/*/deps/* || $program == */target/*/build/* ]] || exec "$program" "$@"
options=()
arguments=("$@")
while [ $# -gt 0 ]; do
  case $1 in
    --skip) shift ;;
    --exact | --skip=*) ;;
    --test-threads | --format | --color | --logfile | --shuffle-seed | -Z) options+=("$1" "$2"); shift ;;
    -*) options+=("$1") ;;
  esac
  shift
done
mapfile -t tests < <("$program" "${arguments[@]}" --list --format terse | sed -n 's/: test$//p' |
  awk -v shard="$SHARD" -v shards="$SHARDS" 'NR % shards == shard % shards')
if [ ${#tests[@]} -eq 0 ]; then
  echo "no test of $(basename "$program") falls to shard $SHARD of $SHARDS"
  exit 0
fi
exec "$program" "${options[@]}" --exact "${tests[@]}"
