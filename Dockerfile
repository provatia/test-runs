# The release images of the kernel, of the LTI tool, and of the assessment
# platform, the targets `kernel`, `lti-tool`, and `platform`;
# docs/installing.md#images-of-your-own-registry says what they hold.
#
# The executables are built in one stage and the bundles in another, which the
# targets share, so that building the images compiles the workspace once. The
# code of the dependencies runs in these stages alone, away from what the
# machine that builds holds.

FROM rust:1.100.1-alpine@sha256:18f976945a72e7862f00f6aa3b3c96e4abb0db4316dbb098498b0eb1b936c915 AS build
WORKDIR /src
# Of the npm packages the crates read these stylesheets alone, so that a change
# of an interface compiles no crate again.
COPY Cargo.toml Cargo.lock LICENSE ./
COPY crates crates
COPY docs/kernel-api/openapi.json docs/kernel-api/openapi.json
COPY packages/tokens/src/parts packages/tokens/src/parts
COPY tools tools
# jq writes the bills below. The fonts of the documents of score reports are
# each checked against its checksum, whichever curl the package index gives.
RUN apk add --no-cache curl jq && crates/provatia-platform/fonts/fetch-fonts.sh
# What CI sets to compile in less time. Without them Cargo.toml says how a
# release is compiled.
ARG CARGO_PROFILE_RELEASE_LTO CARGO_PROFILE_RELEASE_CODEGEN_UNITS CARGO_PROFILE_RELEASE_OPT_LEVEL
# Only the downloaded crates are cached between builds. A cached target
# directory would let cargo, which judges what to rebuild by the times of
# the files, keep a crate compiled from older sources than those copied.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    cargo build --release --locked --package provatia-kernel --package provatia-lti-tool \
      --package provatia-platform \
      --bin provatia-kernel --bin provatia-lti-tool --bin provatia-platform \
    && cp target/release/provatia-kernel target/release/provatia-lti-tool \
      target/release/provatia-platform /usr/local/bin/ \
    && mkdir -p /var/lib/provatia
# After the executables, so that a change of a notice compiles no crate again.
COPY scripts/executable-notices.sh scripts/
COPY scripts/notices scripts/notices
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    for service in provatia-kernel provatia-lti-tool provatia-platform; do \
      scripts/executable-notices.sh $service /notices/$service \
        /etc/ssl/certs/ca-certificates.crt \
      || exit 1; \
    done \
    && cp crates/provatia-platform/fonts/fetched/OFL-*.txt /notices/provatia-platform/

FROM ghcr.io/pnpm/pnpm:12.26.0@sha256:a786cedd8eb12b4952d107fc1fd803b1f5dbd09bbe6b3ff324bdbabcb582e842 AS bundles
WORKDIR /src
COPY package.json pnpm-lock.yaml pnpm-workspace.yaml tsconfig.base.json tsconfig.build.json ./
COPY patches patches
COPY docs docs
COPY scripts/generate-api-types.ts scripts/
COPY scripts/bundles scripts/bundles
COPY packages packages
# In one command, since pnpm leaves the Node.js that package.json names in the
# cache and links it from there. The root brings that and TypeScript. A file
# that a bundle takes as it is keeps its mode, by which the images' user could
# not read it from a checkout made with a umask of 077.
RUN --mount=type=cache,target=/var/cache/pnpm \
    pnpm install --frozen-lockfile --store-dir /var/cache/pnpm \
      --filter provatia --filter './packages/*' \
    && pnpm build \
    && chmod -R go+rX packages/*/dist

FROM scratch AS kernel
COPY --from=build /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/ca-certificates.crt
COPY --from=build /usr/local/bin/provatia-kernel /usr/local/bin/provatia-kernel
COPY --from=build /notices/provatia-kernel /usr/share/doc/provatia-kernel
# The directory of a filesystem object store, owned by the image's user. A
# new volume mounted on it receives what the image holds there (Docker
# documentation, "Volumes", "Populate a volume using a container"), and the
# kernel of installation/compose.yaml, whose check imports a package,
# stores assets in such a volume.
COPY --from=build --chown=10001:10001 /var/lib/provatia /var/lib/provatia
# A user that exists nowhere else, by number, which a runtime's check that
# the image does not run as root can verify.
USER 10001:10001
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/provatia-kernel"]
CMD ["serve"]

FROM scratch AS lti-tool
COPY --from=build /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/ca-certificates.crt
COPY --from=build /usr/local/bin/provatia-lti-tool /usr/local/bin/provatia-lti-tool
COPY --from=build /notices/provatia-lti-tool /usr/share/doc/provatia-lti-tool
COPY --from=bundles /src/packages/player/dist/bundle /usr/share/provatia-lti-tool/player
# The user of the kernel's image.
USER 10001:10001
ENV PROVATIA_LTI_PLAYER_DIRECTORY=/usr/share/provatia-lti-tool/player
EXPOSE 8081
ENTRYPOINT ["/usr/local/bin/provatia-lti-tool"]
CMD ["serve"]

FROM scratch AS platform
COPY --from=build /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/ca-certificates.crt
COPY --from=build /usr/local/bin/provatia-platform /usr/local/bin/provatia-platform
COPY --from=build /notices/provatia-platform /usr/share/doc/provatia-platform
COPY --from=bundles /src/packages/staff-interface/dist /usr/share/provatia-platform/staff
COPY --from=bundles /src/packages/candidate-interface/dist /usr/share/provatia-platform/candidate
COPY --from=build /src/crates/provatia-platform/fonts/fetched /usr/share/provatia-platform/fonts
# The user of the kernel's image.
USER 10001:10001
ENV PROVATIA_PLATFORM_STAFF_INTERFACE_DIRECTORY=/usr/share/provatia-platform/staff \
    PROVATIA_PLATFORM_CANDIDATE_INTERFACE_DIRECTORY=/usr/share/provatia-platform/candidate \
    PROVATIA_PLATFORM_FONT_DIRECTORY=/usr/share/provatia-platform/fonts
EXPOSE 8082
ENTRYPOINT ["/usr/local/bin/provatia-platform"]
CMD ["serve"]
