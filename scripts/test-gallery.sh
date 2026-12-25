#!/usr/bin/env bash
# Runs the tests of a package's gallery, `packages/player-components`,
# `packages/staff-interface`, or `packages/candidate-interface`, given as the
# first argument, in the image of `scripts/gallery-image`, which it builds:
# the Playwright image, with the fonts CI adds to it too, against what the
# package's `build-gallery` built, or an interface's `build`. The image has
# the Playwright version of the pnpm catalog, whose browsers another lacks.
# Further arguments are passed to `playwright test`, such as
# `--update-snapshots`, `--grep`, or `--config test/pictures` for the staff's
# screens.
#
# Usage: scripts/test-gallery.sh <package directory> [playwright test arguments]
set -euo pipefail
cd "$(dirname "$0")/.."
package="${1:?the package directory, such as packages/staff-interface}"
shift

# Runs the tests of the project $2 of the gallery's configuration on the
# platform $1. Further arguments may leave a project without a test, and the
# candidate's pages and the staff's screens have screenshots alone.
run_project() {
  local platform=$1 project=$2 image=provatia-gallery:${1#linux/}
  shift 2
  docker build --quiet --platform "$platform" --tag "$image" \
    scripts/gallery-image >/dev/null || return
  docker run --rm --ipc=host --platform "$platform" --volume "$PWD":/work \
    --workdir "/work/$package" "$image" \
    node_modules/.bin/playwright test --config test/gallery \
    --project "$project" --output "test-results/$project" "$@"
}

# The screenshots are compared on linux/amd64, as on CI's runners, on any
# host: Chromium rasterises text and edges differently on arm64. The other
# checks read no pixels, and run without that emulation, which slows them.
failed=
run_project linux/amd64 screenshots ${1+--pass-with-no-tests "$@"} || failed=1
run_project "$(docker version --format '{{.Server.Os}}/{{.Server.Arch}}')" checks \
  --pass-with-no-tests "$@" || failed=1
[ -z "$failed" ]
