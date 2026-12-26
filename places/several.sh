#!/usr/bin/env bash
# Does several pieces of work one after the other on one machine, each of which
# keeps its pictures and logs in a directory of its own.
# several.sh <name> <command> [<name> <command>]...
set -uo pipefail
kept=$KEPT
while [ $# -ge 2 ]; do
  echo
  echo "######## $(date +%T) $1: $2"
  mkdir -p "$kept/$1"
  KEPT=$kept/$1 bash -c "$2"
  echo "######## $(date +%T) $1 ended with $?"
  shift 2
done
