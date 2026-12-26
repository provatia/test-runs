#!/usr/bin/env bash
# images.sh build: builds the images of performance/environment, and keeps them for the runs to come.
# images.sh load <run>: takes those that the run <run> kept.
set -euo pipefail
cd "$(dirname "$0")/.."
case $1 in
build)
  begun=$SECONDS
  docker compose --file performance/environment/compose.yaml build migrate platform-migrate
  echo "the images took $((SECONDS - begun)) s"
  docker save provatia-kernel:performance provatia-platform:performance | zstd -T0 -q -o "$KEPT/images.tar.zst"
  ls -l "$KEPT"
  ;;
load)
  into=$(mktemp -d)
  gh run download "$2" --repo provatia/test-runs --name kept-1 --dir "$into"
  zstd -d -c "$into/images.tar.zst" | docker load
  rm -r "$into"
  ;;
esac
docker images --format '{{.Repository}}:{{.Tag}} {{.Size}}' | grep provatia
