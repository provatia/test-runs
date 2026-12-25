#!/usr/bin/env bash
# Validates the QTI documents, content package manifests, and PNP documents
# under the given directories, offline: QTI documents against the QTI 3.0.1
# XSD, files named imsmanifest.xml against the QTI 3 content package
# manifest XSD, and files named pnp.xml against the XSD of the QTI 3 profile
# of AccessForAll PNP 3.0.
# catalog.xml maps the schema locations to the copies that fetch-sources.sh
# stores under conformance/sources/, so run that script first.
#
# Usage: conformance/validate-documents.sh <directory>...
set -euo pipefail

if [ "$#" -eq 0 ]; then
  echo "usage: conformance/validate-documents.sh <directory>..." >&2
  exit 2
fi

here=$(cd "$(dirname "$0")" && pwd)
qti=$here/sources/purl.imsglobal.org/spec/qti/v3p0/schema/xsd/imsqti_asiv3p0p1_v1p0.xsd
manifest=$here/sources/purl.imsglobal.org/spec/qti/v3p0/schema/xsd/imsqtiv3p0_imscpv1p2_v1p0.xsd
pnp=$here/sources/purl.imsglobal.org/spec/qti/v3p0/schema/xsd/imsqtiv3p0_afa3p0pnp_v1p0.xsd
for schema in "$qti" "$manifest" "$pnp"; do
  if [ ! -f "$schema" ]; then
    echo "missing $schema: run conformance/fetch-sources.sh first" >&2
    exit 1
  fi
done

export XML_CATALOG_FILES="$here/catalog.xml"
directories=("$@")
failed=0

# Validates against the schema $1 the files that the find expressions after
# it select, and goes on after one that fails, so that a run reports the
# documents of every kind.
validate() {
  schema=$1
  shift
  find "${directories[@]}" "$@" \
    -exec xmllint --noout --nonet --schema "$schema" {} + || failed=1
}

validate "$qti" -name '*.xml' ! -name imsmanifest.xml ! -name pnp.xml
validate "$manifest" -name imsmanifest.xml
validate "$pnp" -name pnp.xml
exit "$failed"
