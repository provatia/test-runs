#!/usr/bin/env bash
# Runs the visual tests of `packages/player-components`,
# `packages/staff-interface`, or `packages/candidate-interface`, those of its
# gallery, `test/gallery`, and of its pages, `test/pictures`, against what the
# package's `build-gallery` and `build` built, in the image of
# `scripts/gallery-image`, which it builds: it has the Playwright version of
# the pnpm catalog, whose browsers another lacks. `--config test/pictures`
# takes the pages alone. Further arguments are passed to `playwright test`,
# such as `--update-snapshots` or `--grep`.
#
# Usage: scripts/test-gallery.sh <package directory> [--config <directory>] [playwright test arguments]
set -euo pipefail
cd "$(dirname "$0")/.."
package="${1:?the package directory, such as packages/staff-interface}"
shift
if [[ ${1-} == --config ]]; then
  configurations=("${2:?the directory of a configuration, such as test/pictures}")
  shift 2
else
  configurations=()
  for configuration in test/gallery test/pictures; do
    [[ ! -d $package/$configuration ]] || configurations+=("$configuration")
  done
  : "${configurations[0]:?$package has neither test/gallery nor test/pictures}"
fi

# Runs the tests of the project $3 of the configuration $2 on the platform $1.
# Further arguments may leave a project without a test, and the candidate's
# pages and the staff's screens have screenshots alone.
run_project() {
  local platform=$1 configuration=$2 project=$3 image=provatia-gallery:${1#linux/}
  shift 3
  docker build --quiet --platform "$platform" --tag "$image" \
    scripts/gallery-image >/dev/null || return
  docker run --rm --ipc=host --platform "$platform" --volume "$PWD":/work \
    --workdir "/work/$package" "$image" \
    node_modules/.bin/playwright test --config "$configuration" --project "$project" \
    --output "test-results/${configuration#test/}-$project" "$@"
}

# The screenshots are compared on linux/amd64, as on CI's runners, on any
# host: Chromium rasterises text and edges differently on arm64. The other
# checks read no pixels, and run without that emulation, which slows them.
native=$(docker version --format '{{.Server.Os}}/{{.Server.Arch}}')
failed=
for configuration in "${configurations[@]}"; do
  run_project linux/amd64 "$configuration" screenshots ${1+--pass-with-no-tests "$@"} || failed=1
  run_project "$native" "$configuration" checks --pass-with-no-tests "$@" || failed=1
done
[ -z "$failed" ]
