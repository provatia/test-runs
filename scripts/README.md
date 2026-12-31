# Scripts

What checks, starts, and releases the repository as a whole, run from its root. The header of each script says what it does and what it needs.

## Layout

| Path | Holds |
|---|---|
| `check.sh`, `check-*.ts` | `pnpm check`, and the checks it runs: each prints `<place>: <what is wrong>`, and `test/` shows that each rule finds what breaks it |
| `test-*.sh`, `test-*.ts` | The suites that run against a kernel or an installation, or in the image of `gallery-image/` ([Testing](../docs/testing.md)) |
| `gallery-image/` | The container image the galleries' screenshots are taken in |
| `compose.yaml` | The checks that run from an image: the shell scripts, and every commit for secrets |
| `serve-local.sh` | The [local start](../README.md#run-the-whole-system-locally) |
| `build-release.ts` | The [release build](../docs/releasing.md) |
| `executable-notices.sh`, `notices/` | The licences, the notices, and the software bill of materials of an executable, in a release and in an image, and the texts that nothing it is built from brings along |
| `bundles/` | What the bundles of the player and of both interfaces take beside Vite: plugins of their builds, the compressed copies that a service sends, and what the measurements of their size read |
| `generate-api-types.ts` | What the builds of `@provatia/kernel-client` and `@provatia/platform-client` write the types of the two APIs with |
| `changed-parts.sh` | What each job of CI runs for a change |
| `lib/` | What the scripts share, and what one of them keeps apart for its test |
