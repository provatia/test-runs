# The step of the scripts that deliver content through an installation's
# kernel, which source this file after bounds.sh: importing a package and
# delivering its test through the kernel's HTTP API.
# shellcheck shell=bash

# Imports the package whose root is the first argument's directory into the
# tenant of the API credential of the third, through the kernel at the
# second, delivers its test at the path of the fifth, and prints the
# delivery's identifier. The package is zipped in the directory of the
# fourth.
deliver_package() {
  local root=$1 kernel=$2 credential=$3 work=$4 test_path=$5
  local archive
  archive="$work/$(basename "$root").zip"
  (cd "$root" && zip -q -r "$archive" .)
  local imported
  imported=$(api "$kernel/v1/packages" --header "Authorization: Bearer $credential" \
    --header "Content-Type: application/zip" --data-binary "@$archive")
  api --header "Authorization: Bearer $credential" "$kernel/v1/deliveries" \
    --json "$(jq --exit-status --arg path "$test_path" \
      '.tests[] | select(.path == $path) | { test: .id, test_version: .version }' <<<"$imported")" |
    jq --raw-output '.id'
}
