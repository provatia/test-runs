#!/usr/bin/env bash
# Runs the command, and prints how it ended in the form github-run.sh reads.
run=$(dirname "$0")
echo "github-run: the command begins"
if [ "$SHARDS" -gt 1 ]; then
  export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER=$run/one-share.sh
fi
begun=$SECONDS
bash "$run/command"
status=$?
echo "github-run: the command ended with $status after $((SECONDS - begun)) s"
exit $status
