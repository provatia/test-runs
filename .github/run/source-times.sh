#!/usr/bin/env bash
# Gives each file that is as target/ was compiled from one old time, and each
# that changed since, with the directory it is in, the present: Cargo takes
# a file for changed by its time, and a checkout gives every file a new one.
set -euo pipefail
old=@1000000000
{
  git ls-tree -r -z --name-only HEAD
  git ls-tree -r -d -z --name-only HEAD
} | xargs -0 touch --no-create --no-dereference --date="$old"
[ -f target/sources ] || exit 0
changed=0
while IFS=$'\t' read -r _ path; do
  changed=$((changed + 1))
  [ ! -e "$path" ] || touch "$path"
  while [ ! -d "${path%/*}" ] && [[ $path == */* ]]; do path=${path%/*}; done
  [[ $path != */* ]] || touch "${path%/*}"
done < <(comm -3 target/sources <(git ls-tree -r HEAD | sort) | sed 's/^\t//')
echo "$changed entries differ from what the cache was compiled from"
