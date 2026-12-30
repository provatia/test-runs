#!/bin/sh
# Writes into a directory what the executable of a service, as this computer
# builds it, is handed out with:
#
# - `LICENSE`, Provatia's own;
# - `third-party-notices.txt`, the licences and notices of the crates it is
#   built from, those in a comment of a source included, and of the musl that
#   the toolchain links into it, if any. Each text stands once, below the parts
#   that carry it;
# - `rust-standard-library.html`, those of the standard library, as the
#   toolchain gives them;
# - `<service>.cdx.json`, its software bill of materials, in the CycloneDX 1.6
#   form (https://cyclonedx.org/docs/1.6/json/) that `pnpm sbom` writes for
#   the npm packages. The crate cargo-cyclonedx is not used: its bill holds
#   the paths of the computer that builds it.
#
# An image holds a list of certificate authorities besides. Given the path of
# the list on the Alpine Linux that the image takes it from, both files name
# its package too.
#
# Fails when a crate carries no licence and does not offer Apache-2.0, whose
# text is then the repository's, and when `notices/` lacks the text of the
# musl linked.
#
# Usage: scripts/executable-notices.sh <service> <directory> [<authorities>]
#
# A POSIX shell runs it, the one of the image that builds the executables.
set -eu
# Every computer sorts alike, so that each writes the same.
export LC_ALL=C
cd "$(dirname "$0")/.."
service=$1
directory=$2
authorities=${3-}

mkdir -p "$directory"
cp LICENSE "$directory/"
cp "$(rustc --print sysroot)/share/doc/rust/COPYRIGHT-library.html" \
  "$directory/rust-standard-library.html"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# Has the part $1 of the version $2, under the licence $3, carry the text of
# the file $4.
carry() {
  text=$work/$(cksum <"$4" | tr ' ' -)
  cp "$4" "$text.text"
  echo "$1 v$2 ($3)" >>"$text.carriers"
}

# What the executable holds, a line of `<name>|<version>|<licence>|<package
# URL>|<CPE name>` for each part. A crate of the workspace is in no registry,
# so it has neither address.
cargo tree --locked --edges normal,no-proc-macro --prefix none --no-dedupe \
  --format '{p}|{l}' --package "$service" >"$work/tree"
awk -F '|' '{
  split($1, crate, " ")
  version = substr(crate[2], 2)
  gsub("/", " OR ", $2)
  url = crate[3] == "" ? "pkg:cargo/" crate[1] "@" version : ""
  print crate[1] "|" version "|" $2 "|" url "|"
}' "$work/tree" | sort -u >"$work/parts"

# Prints each comment that grants a licence, such as that of a file taken from
# elsewhere, and once, as the first source has it, where only its years differ.
# shellcheck disable=SC2016 # The fields are awk's.
licences_in_comments='
  function end() {
    text = tolower(comment)
    if (text ~ /copyright/ &&
      text ~ /redistribution and use|permission (is hereby granted|to use, copy)/) {
      gsub(/[^a-z]/, "", text)
      if (!(text in seen)) print comment
      seen[text] = 1
    }
    comment = ""
  }
  FNR == 1 { end(); inside = 0 }
  /^[ \t]*\/\*/ { inside = 1 }
  inside || /^[ \t]*\/\// {
    comment = comment $0 "\n"
    if (/\*\//) inside = 0
    next
  }
  comment { end() }
  END { end() }'

sources=${CARGO_HOME:-$HOME/.cargo}/registry/src
while IFS='|' read -r name version licence url _; do
  if [ -z "$url" ]; then
    continue
  fi
  find "$sources"/*/"$name-$version" -type f \( -name '[Ll][Ii][Cc][Ee][Nn]*' \
    -o -name 'COPYING*' -o -name 'COPYRIGHT*' -o -name 'NOTICE*' \
    -o -name 'UNLICENSE*' \) >"$work/files"
  if [ ! -s "$work/files" ]; then
    case $licence in
      *Apache-2.0*) echo crates/provatia-qti/LICENSE >"$work/files" ;;
      *)
        echo "$name $version carries no licence text" >&2
        exit 1
        ;;
    esac
  fi
  while read -r file; do
    carry "$name" "$version" "$licence" "$file"
  done <"$work/files"
  find "$sources"/*/"$name-$version" -type f \( -name '*.rs' -o -name '*.[chS]' \) \
    -print0 | sort -z | xargs -0 awk "$licences_in_comments" >"$work/comments"
  if [ -s "$work/comments" ]; then
    carry "$name" "$version" "$licence" "$work/comments"
  fi
done <"$work/parts"

version=$(rustc --version | cut -d ' ' -f 2)
echo "rust-std|$version|MIT OR Apache-2.0||cpe:2.3:a:rust-lang:rust:$version:*:*:*:*:*:*:*" \
  >>"$work/parts"

musl=$(rustc --print target-libdir)/self-contained/libc.a
if [ -f "$musl" ]; then
  version=$(strings "$musl" | grep -x '1\.[0-9]*\.[0-9]*')
  notice=scripts/notices/musl-$version.txt
  if [ ! -f "$notice" ]; then
    echo "The toolchain links musl $version: keep the file COPYRIGHT of that release as $notice" >&2
    exit 1
  fi
  carry musl "$version" MIT "$notice"
  echo "musl|$version|MIT||cpe:2.3:a:musl-libc:musl:$version:*:*:*:*:*:*:*" \
    >>"$work/parts"
fi

if [ -n "$authorities" ]; then
  # Such as `<authorities> is owned by ca-certificates-bundle-20261020-r0`.
  package=$(apk info --who-owns "$authorities")
  package=${package##* }
  name=${package%-*-*}
  version=${package#"$name"-}
  cat >"$work/authorities" <<END
The image holds Mozilla's certificate authorities in
$authorities, under the Mozilla Public License 2.0,
whose text is at https://www.mozilla.org/MPL/2.0/. Their source is at
https://gitlab.alpinelinux.org/alpine/ca-certificates/-/tree/${version%-r*}
END
  carry "$name" "$version" "MPL-2.0 AND MIT" "$work/authorities"
  echo "$name|$version|MPL-2.0 AND MIT|pkg:apk/alpine/$name@$version|" \
    >>"$work/parts"
fi

for carriers in "$work"/*.carriers; do
  echo "--------------------------------------------------------------------------------"
  sort -u "$carriers"
  echo
  cat "${carriers%.carriers}.text"
  echo
done >"$directory/third-party-notices.txt"

jq --null-input --raw-input --arg service "$service" '
  [
    inputs / "|"
    | { type: "library", name: .[0], version: .[1], purl: .[3], cpe: .[4],
        licenses: [{ expression: .[2] }] }
    | del(.purl, .cpe | select(. == ""))
  ]
  | {
      bomFormat: "CycloneDX",
      specVersion: "1.6",
      version: 1,
      metadata: {
        component: (.[] | select(.name == $service) | { type: "application", name, version })
      },
      components: map(select(.name != $service))
    }' "$work/parts" >"$directory/$service.cdx.json"
