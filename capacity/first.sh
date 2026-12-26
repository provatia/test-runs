#!/usr/bin/env bash
# Proves that the environment comes up on this machine and that every check
# works, and keeps the images for the runs to come.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
node --version
"$here/machine.sh"
"$here/images.sh" build
PERFORMANCE_IMAGES_BUILT=1 node "$here/../performance/measure.ts" --short
