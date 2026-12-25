#!/usr/bin/env bash
# Fetches the QTI information model and the public schemas, response processing
# templates, and examples that the conformance suite, the QTI library tests, and
# the package tests read, and the other public specifications that the QTI
# area cites, so that a reader can check what it quotes of them.
# They are not committed, to avoid redistributing them.
#
# Each file is stored under sources/ at the path of its URL, so the absolute
# schemaLocation URLs inside the schemas map to local files by prefix. Each
# file must match its SHA-256 checksum in sources.sha256, or the script fails
# naming it. A file with no entry fails too, unless --record is given, which
# adds its checksum to sources.sha256 for review in the commit that adds it.
#
# The pages that 1EdTech's site renders under www.imsglobal.org/spec/, such
# as the QTI 3 Conformance Certification Guide and the CAT 1.0 implementation
# guide, carry a Drupal theme_token that changes with each request, and are
# stored without the line that holds it. The PNP examples of the QTI 3 Best
# Practices and Implementation Guide are extracted from its page into
# sources/pnp-examples/, one file per example in the order of the page, and
# each is checked as a fetched file is; that page itself has no checksum.
#
# Usage: conformance/fetch-sources.sh [--record]
set -euo pipefail

record=false
case "${1-}" in
  "") ;;
  --record) record=true ;;
  *)
    echo "usage: conformance/fetch-sources.sh [--record]" >&2
    exit 2
    ;;
esac

cd "$(dirname "$0")"

qti_examples_commit=7cde716e59319d1a65e23a8ca5ed48dbf4ea4c00
guide=https://www.imsglobal.org/spec/qti/v3p0/impl

urls="
https://www.imsglobal.org/sites/default/files/spec/qti/v3/info/imsqti_asi_v3p0p1_infomodel_v1p0.html
https://www.imsglobal.org/spec/qti/v3p0/conf
https://www.imsglobal.org/spec/cat/v1p0/impl
https://www.imsglobal.org/spec/cat/v1p0/info
https://www.imsglobal.org/spec/cat/v1p0/bind
https://www.imsglobal.org/spec/afa/v3p0/info
https://www.w3.org/TR/2006/REC-xinclude-20061115
https://www.w3.org/TR/2004/REC-xmlschema-2-20041028
https://www.w3.org/TR/2004/REC-xmlschema-1-20041028
https://www.w3.org/TR/2000/REC-xml-20001006
https://www.w3.org/TR/2008/REC-xml-20081126
https://www.w3.org/TR/2009/REC-xml-names-20091208
https://www.w3.org/TR/2001/REC-xmlbase-20010627
https://purl.imsglobal.org/spec/qti/v3p0/schema/xsd/imsqti_asiv3p0p1_v1p0.xsd
https://purl.imsglobal.org/spec/qti/v3p0/schema/xsd/imsqtiv3p0_afa3p0pnp_v1p0.xsd
https://purl.imsglobal.org/spec/mathml/v3p0/schema/xsd/mathml3.xsd
https://purl.imsglobal.org/spec/mathml/v3p0/schema/xsd/mathml3-common.xsd
https://purl.imsglobal.org/spec/mathml/v3p0/schema/xsd/mathml3-content.xsd
https://purl.imsglobal.org/spec/mathml/v3p0/schema/xsd/mathml3-presentation.xsd
https://purl.imsglobal.org/spec/mathml/v3p0/schema/xsd/mathml3-strict-content.xsd
https://purl.imsglobal.org/spec/ssml/v1p1/schema/xsd/ssmlv1p1-core.xsd
https://purl.imsglobal.org/spec/ssml/v1p1/schema/xsd/synthesis-nonamespace.xsd
https://purl.imsglobal.org/spec/w3/2001/schema/xsd/XInclude.xsd
https://purl.imsglobal.org/spec/w3/2001/schema/xsd/xml.xsd
https://purl.imsglobal.org/spec/w3/1999/schema/xsd/xlink.xsd
https://purl.imsglobal.org/spec/qti/v3p0/schema/xsd/imsqtiv3p0_imscpv1p2_v1p0.xsd
https://purl.imsglobal.org/spec/qti/v3p0/schema/xsd/imsqtiv3p0_cpextv1p2_v1p0.xsd
https://purl.imsglobal.org/spec/qti/v3p0/schema/xsd/imsqtiv3p0_csmv1p1_v1p0.xsd
https://purl.imsglobal.org/spec/qti/v3p0/schema/xsd/imsqti_metadatav3p0_v1p0.xsd
https://purl.imsglobal.org/spec/qti/v3p0/schema/xsd/imsqti_resultv3p0_v1p0.xsd
https://purl.imsglobal.org/spec/qti/v3p0/schema/xsd/imsqtiv3p0_afa3p0drd_v1p0.xsd
https://purl.imsglobal.org/spec/md/v1p3/schema/xsd/imsmd_loose_v1p3p2.xsd
https://purl.imsglobal.org/spec/md/v1p3/schema/xsd/imsmd_strict_v1p3p2.xsd
https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/match_correct.xml
https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/map_response.xml
https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/map_response_point.xml
https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/CC2_match.xml
https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/CC2_match_basic.xml
https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/CC2_map_response.xml
https://codeload.github.com/1EdTech/qti-examples/tar.gz/$qti_examples_commit
"

checksums=sources.sha256

sha256() {
  if command -v sha256sum >/dev/null; then
    sha256sum "$1" | cut -d ' ' -f 1
  else
    shasum -a 256 "$1" | cut -d ' ' -f 1
  fi
}

failed=0

# Compares the checksum of the file at $2, which is stored at $1, with the
# entry of $1 in sources.sha256, recording it when it has none and --record
# is given. A file that fails is removed, so that the next run fetches it
# again.
check() {
  actual=$(sha256 "$2")
  recorded=$(awk -v path="$1" '$2 == path { print $1 }' "$checksums")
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

fetch() {
  curl --proto '=https' --connect-timeout 10 --max-time 600 \
    --retry 5 --retry-all-errors --silent --show-error --fail --location --output "$2" "$1"
}

# A file is checked before it takes its place, so that one that fails is
# fetched again by the next run.
for url in $urls; do
  path="sources/${url#https://}"
  if [ -f "$path" ]; then
    check "$path" "$path"
  else
    mkdir -p "$(dirname "$path")"
    fetch "$url" "$path.partial"
    case "$url" in
      https://www.imsglobal.org/spec/*)
        sed '/theme_token/d' "$path.partial" >"$path.stripped"
        mv "$path.stripped" "$path.partial"
        ;;
    esac
    check "$path" "$path.partial"
    if [ -f "$path.partial" ]; then
      mv "$path.partial" "$path"
    fi
  fi
done

if [ "$failed" -ne 0 ]; then
  exit 1
fi

pnp_examples=sources/pnp-examples
if [ ! -d "$pnp_examples" ]; then
  mkdir -p "$pnp_examples.partial"
  page="$pnp_examples.partial/page.html"
  fetch "$guide" "$page"
  # The HTML parser reports each HTML5 element of the page as an invalid tag,
  # so its errors are not shown.
  listing="//pre[contains(., 'access-for-all-pnp')]"
  count=$(xmllint --html --xpath "count($listing)" "$page" 2>/dev/null)
  if [ "$count" -eq 0 ]; then
    echo "no PNP example found in $guide" >&2
    exit 1
  fi
  # The page indents the examples with no-break spaces, which XML does not
  # read as whitespace.
  no_break_space=$(printf '\302\240')
  number=1
  while [ "$number" -le "$count" ]; do
    example=$(xmllint --html --xpath "string(($listing)[$number])" "$page" 2>/dev/null)
    printf '%s\n' "$example" | LC_ALL=C sed "s/$no_break_space/ /g" \
      >"$pnp_examples.partial/$(printf '%02d' "$number").xml"
    number=$((number + 1))
  done
  rm "$page"
  mv "$pnp_examples.partial" "$pnp_examples"
fi
while read -r _ path; do
  if [ ! -f "$path" ]; then
    echo "recorded in $checksums, and not among the sources: $path" >&2
    failed=1
  fi
done <"$checksums"
for example in "$pnp_examples"/*.xml; do
  check "$example" "$example"
done
# A PNP example that failed is removed with its directory, so that the next
# run extracts the examples again.
if [ "$failed" -ne 0 ]; then
  rm -rf "$pnp_examples"
  exit 1
fi

# The extracted tree records the commit it holds, so that a change of commit
# extracts the new one in its place.
examples=sources/qti-examples
if [ "$(cat "$examples/.commit" 2>/dev/null)" != "$qti_examples_commit" ]; then
  rm -rf "$examples" "$examples.partial"
  mkdir -p "$examples.partial"
  tar -xzf "sources/codeload.github.com/1EdTech/qti-examples/tar.gz/$qti_examples_commit" \
    --strip-components=1 -C "$examples.partial"
  printf '%s\n' "$qti_examples_commit" >"$examples.partial/.commit"
  mv "$examples.partial" "$examples"
fi
echo "sources ok"
