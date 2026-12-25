#!/usr/bin/env bash
# An adapter of the conformance runner's protocol that reports no state, as
# "Running the suite against another implementation" in
# conformance/README.md describes.
set -euo pipefail

subject=item
while IFS= read -r request; do
  case $request in
    '{"open":'*'"subject":{"test":'*) subject='test' ;;
    '{"open":'*) subject='item' ;;
  esac
  printf '{"report":{"%s":{}}}\n' "$subject"
done
