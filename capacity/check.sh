#!/usr/bin/env bash
# Runs, at full length, the checks given after the run that built the images,
# one to a machine: that of the machine's shard. Keeps the baseline it wrote.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
built=$1
shift
checks=("$@")
check=${checks[$((SHARD - 1))]}
"$here/machine.sh"
"$here/images.sh" load "$built"
echo "== $check on shard $SHARD of $SHARDS"
status=0
node "$here/sample.ts" &
sampling=$!
PERFORMANCE_IMAGES_BUILT=1 node "$here/../performance/measure.ts" "$check" || status=$?
kill "$sampling"
cp "$here/../performance/baseline.md" "$KEPT/baseline-$check.md"
echo "== $check ended with $status"
exit "$status"
