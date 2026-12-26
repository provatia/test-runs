# The release images of the kernel, of the LTI tool, and of the assessment
# platform, the targets `kernel`, `lti-tool`, and `platform`;
# docs/installing.md#images-of-your-own-registry says what they hold.
#
# The executables are built in one stage, which the targets share, so that
# building the images compiles the workspace once.

FROM rust:1.100.1-alpine@sha256:18f976945a72e7862f00f6aa3b3c96e4abb0db4316dbb098498b0eb1b936c915 AS build
WORKDIR /src
# The bundles of the interfaces are copied into the images alone, so that a
# change of an interface compiles no crate again.
COPY Cargo.toml Cargo.lock LICENSE ./
COPY crates crates
COPY docs/kernel-api/openapi.json docs/kernel-api/openapi.json
COPY packages/tokens packages/tokens
COPY scripts scripts
COPY tools tools
# The fonts of the documents of score reports, each checked against its
# checksum, whichever curl the package index gives.
RUN apk add --no-cache curl && crates/provatia-platform/fonts/fetch-fonts.sh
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
    && for service in kernel lti-tool platform; do \
         mkdir -p /notices/$service && cp LICENSE /notices/$service/ \
         && scripts/crate-notices.sh provatia-$service >/notices/$service/third-party-notices.txt \
         || exit 1; \
       done \
    && cp crates/provatia-platform/fonts/fetched/OFL-*.txt /notices/platform/ \
    && mkdir -p /var/lib/provatia

FROM scratch AS kernel
COPY --from=build /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/ca-certificates.crt
COPY --from=build /usr/local/bin/provatia-kernel /usr/local/bin/provatia-kernel
COPY --from=build /notices/kernel /usr/share/doc/provatia-kernel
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
COPY --from=build /notices/lti-tool /usr/share/doc/provatia-lti-tool
COPY packages/player/dist/bundle /usr/share/provatia-lti-tool/player
# The user of the kernel's image.
USER 10001:10001
ENV PROVATIA_LTI_PLAYER_DIRECTORY=/usr/share/provatia-lti-tool/player
EXPOSE 8081
ENTRYPOINT ["/usr/local/bin/provatia-lti-tool"]
CMD ["serve"]

FROM scratch AS platform
COPY --from=build /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/ca-certificates.crt
COPY --from=build /usr/local/bin/provatia-platform /usr/local/bin/provatia-platform
COPY --from=build /notices/platform /usr/share/doc/provatia-platform
COPY packages/staff-interface/dist /usr/share/provatia-platform/staff
COPY packages/candidate-interface/dist /usr/share/provatia-platform/candidate
COPY --from=build /src/crates/provatia-platform/fonts/fetched /usr/share/provatia-platform/fonts
# The user of the kernel's image.
USER 10001:10001
ENV PROVATIA_PLATFORM_STAFF_INTERFACE_DIRECTORY=/usr/share/provatia-platform/staff \
    PROVATIA_PLATFORM_CANDIDATE_INTERFACE_DIRECTORY=/usr/share/provatia-platform/candidate \
    PROVATIA_PLATFORM_FONT_DIRECTORY=/usr/share/provatia-platform/fonts
EXPOSE 8082
ENTRYPOINT ["/usr/local/bin/provatia-platform"]
CMD ["serve"]
