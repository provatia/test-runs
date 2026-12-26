#!/usr/bin/env bash
# Builds the three release images and keeps them, and a root filesystem with
# the three programs and what they serve, which WSL on Windows starts.
# Compiled as CI compiles the images, in less time than a release.
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 CARGO_PROFILE_RELEASE_OPT_LEVEL=1
for service in kernel lti-tool platform; do
  docker buildx build --quiet --load --target "$service" --tag "provatia-installation-$service" \
    --build-arg CARGO_PROFILE_RELEASE_LTO --build-arg CARGO_PROFILE_RELEASE_CODEGEN_UNITS \
    --build-arg CARGO_PROFILE_RELEASE_OPT_LEVEL .
done
docker save provatia-installation-kernel provatia-installation-lti-tool provatia-installation-platform |
  gzip > "$KEPT/images.tar.gz"
docker build --quiet --tag provatia-root - <<'DOCKERFILE'
FROM alpine:3.25
RUN apk add --no-cache bash curl
COPY --from=provatia-installation-kernel /usr/local/bin/provatia-kernel /usr/local/bin/
COPY --from=provatia-installation-lti-tool /usr/local/bin/provatia-lti-tool /usr/local/bin/
COPY --from=provatia-installation-lti-tool /usr/share/provatia-lti-tool /usr/share/provatia-lti-tool
COPY --from=provatia-installation-platform /usr/local/bin/provatia-platform /usr/local/bin/
COPY --from=provatia-installation-platform /usr/share/provatia-platform /usr/share/provatia-platform
RUN mkdir -p /objects /settings
DOCKERFILE
container=$(docker create provatia-root)
docker export "$container" | gzip > "$KEPT/root.tar.gz"
ls -l "$KEPT"
docker run --rm provatia-root provatia-platform --version
