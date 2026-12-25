#!/bin/sh
# Writes to standard output the licences and notices of the crates that the
# executables of the crates named are built from, for the target they are
# built for on this computer: each text once, below the crates that carry
# it. Fails when a crate carries none and does not offer Apache-2.0, whose
# text is then the repository's.
#
# Usage: scripts/crate-notices.sh provatia-kernel [crate ...]
#
# A POSIX shell runs it, the one of the image that builds the executables.
set -eu
cd "$(dirname "$0")/.."

packages=
for crate in "$@"; do
  packages="$packages --package $crate"
done
sources=${CARGO_HOME:-$HOME/.cargo}/registry/src
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# Adds the text of the file $2 to what the crate $1 carries.
add() {
  text=$work/$(cksum <"$2" | tr ' ' -)
  cp "$2" "$text.text"
  echo "$1" >>"$text.crates"
}

# shellcheck disable=SC2086 # Each word is an argument.
cargo tree --locked --edges normal,no-proc-macro --prefix none --no-dedupe --format '{p}|{l}' $packages >"$work/tree"
grep ' v' "$work/tree" | grep -v '(/' | sort -u >"$work/crates"
while IFS='|' read -r crate licence; do
  found=
  for file in "$sources"/*/"${crate% v*}-${crate##* v}"/*; do
    case ${file##*/} in
      [Ll][Ii][Cc][Ee][Nn]* | COPYING* | NOTICE* | UNLICENSE*)
        if [ -f "$file" ]; then
          add "$crate ($licence)" "$file"
          found=1
        fi
        ;;
    esac
  done
  if [ -z "$found" ]; then
    case $licence in
      *Apache-2.0*) add "$crate ($licence)" crates/provatia-qti/LICENSE ;;
      *)
        echo "$crate carries no licence text" >&2
        exit 1
        ;;
    esac
  fi
done <"$work/crates"

for crates in "$work"/*.crates; do
  echo "--------------------------------------------------------------------------------"
  sort -u "$crates"
  echo
  cat "${crates%.crates}.text"
  echo
done
