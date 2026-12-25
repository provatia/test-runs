#!/bin/sh
# Fetches the fonts that the score reports' PDF documents embed, Noto Sans,
# Noto Sans JP, Noto Sans KR, and Noto Sans Arabic, each Regular and static,
# with the SIL Open Font License 1.1 of the two projects that publish them,
# into fetched/, which PROVATIA_PLATFORM_FONT_DIRECTORY names. They are not
# committed, to keep megabytes of fonts out of the history.
#
# Each file must match its SHA-256 checksum in fonts.sha256, or the script
# fails naming it. A file with no entry fails too, unless --record is given,
# which adds its checksum to fonts.sha256 for review in the commit that adds
# it.
#
# With --formulas it fetches instead Noto Sans Math, of the same project, from
# which packages/tokens/scripts/cut-formula-font.ts cuts the font of formulas.
#
# Usage: crates/provatia-platform/fonts/fetch-fonts.sh [--formulas] [--record]
#
# A POSIX shell runs it, with curl, as the image that builds the assessment
# platform does.
set -eu

record=false
formulas=false
for argument in "$@"; do
  case "$argument" in
    --record) record=true ;;
    --formulas) formulas=true ;;
    *)
      echo "usage: crates/provatia-platform/fonts/fetch-fonts.sh [--formulas] [--record]" >&2
      exit 2
      ;;
  esac
done

cd "$(dirname "$0")"

# The published builds of the Noto project, and the repository of its fonts
# of Chinese, Japanese, and Korean.
noto=https://raw.githubusercontent.com/notofonts/notofonts.github.io/1b7533d520de10deaac4179bd5c4735410868e2f
cjk=https://raw.githubusercontent.com/notofonts/noto-cjk/f8d157532fbfaeda587e826d4cd5b21a49186f7c

# Each file, as the name it is stored under and the URL it is fetched from.
files="
NotoSans-Regular.ttf $noto/fonts/NotoSans/unhinted/ttf/NotoSans-Regular.ttf
NotoSansArabic-Regular.ttf $noto/fonts/NotoSansArabic/unhinted/ttf/NotoSansArabic-Regular.ttf
OFL-Noto.txt $noto/fonts/LICENSE
NotoSansJP-Regular.otf $cjk/Sans/SubsetOTF/JP/NotoSansJP-Regular.otf
NotoSansKR-Regular.otf $cjk/Sans/SubsetOTF/KR/NotoSansKR-Regular.otf
OFL-Noto-CJK.txt $cjk/Sans/LICENSE
"
if [ "$formulas" = true ]; then
  files="
NotoSansMath-Regular.ttf $noto/fonts/NotoSansMath/unhinted/ttf/NotoSansMath-Regular.ttf
OFL-Noto.txt $noto/fonts/LICENSE
"
fi

checksums=fonts.sha256

sha256() {
  if command -v sha256sum >/dev/null; then
    sha256sum "$1" | cut -d ' ' -f 1
  else
    shasum -a 256 "$1" | cut -d ' ' -f 1
  fi
}

failed=0

# Compares the checksum of the file at $2, which is stored as $1, with the
# entry of $1 in fonts.sha256, recording it when it has none and --record is
# given. A file that fails is removed, so that the next run fetches it
# again.
check() {
  actual=$(sha256 "$2")
  recorded=$(awk -v name="$1" '$2 == name { print $1 }' "$checksums")
  if [ -z "$recorded" ] && [ "$record" = true ]; then
    printf '%s  %s\n' "$actual" "$1" >>"$checksums"
    echo "recorded $1"
  elif [ -z "$recorded" ]; then
    echo "no checksum recorded for $1: review it, then run with --record" >&2
    rm "$2"
    failed=1
  elif [ "$recorded" != "$actual" ]; then
    echo "checksum mismatch for $1: recorded $recorded, fetched $actual" >&2
    rm "$2"
    failed=1
  fi
}

mkdir -p fetched
# A file is checked before it takes its place, so that one that fails is
# fetched again by the next run.
printf '%s\n' "$files" | while read -r name url; do
  [ -n "$name" ] || continue
  path=fetched/$name
  if [ -f "$path" ]; then
    check "$name" "$path"
  else
    curl --proto '=https' --connect-timeout 10 --max-time 600 \
      --retry 5 --retry-all-errors --silent --show-error --fail --location \
      --output "$path.partial" "$url"
    check "$name" "$path.partial"
    if [ -f "$path.partial" ]; then
      mv "$path.partial" "$path"
    fi
  fi
  [ "$failed" -eq 0 ] || exit 1
done
echo "fonts ok"
