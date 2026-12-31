#!/usr/bin/env bash
# Runs the command on a machine that is no Linux one, and prints how it ended
# in the form github-run.sh reads, as command.sh does on Linux, whose tools
# this one lacks.
echo "github-run: the command begins"
begun=$SECONDS
printed=$(mktemp)
bash "$(dirname "$0")/command" > "$printed" 2>&1 &
command=$!
finish() {
  echo "github-run: the log, packed"
  gzip --best < "$printed" | base64 | tr -d '\r\n' | fold -w 4000
  echo
  echo "github-run: the log ends"
  echo "github-run: the command ended with $1 after $((SECONDS - begun)) s"
  exit "$1"
}
# The runner says so before it kills a run that is cancelled.
trap 'finish 130' INT TERM
wait "$command"
finish $?
