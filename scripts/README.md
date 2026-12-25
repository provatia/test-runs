# Scripts

What checks, starts, and releases the repository as a whole, run from its root. The header of each script says what it does and what it needs.

## Layout

| Path | Holds |
|---|---|
| `check.sh`, `check-*.ts` | `pnpm check`, and the checks it runs: each prints `<place>: <what is wrong>`, and `test/` shows that each rule finds what breaks it |
| `test-*.sh`, `test-*.ts` | The suites that run against a kernel or an installation, or in the image of `gallery-image/` ([Testing](../docs/testing.md)) |
| `gallery-image/` | The container image the galleries' screenshots are taken in |
| `serve-local.sh`, `example-host-page.html` | The [local start](../docs/kernel.md#local-start), and the page it serves |
| `build-release.ts`, `crate-notices.sh` | The [release build](../docs/releasing.md), and the notices of the crates an executable holds |
| `compress-bundle.ts` | The last step of the `build` of each bundle that a service serves |
| `changed-parts.ts` | What each job of CI runs for a change |
| `report-api-coverage.ts` | Which promises of an [API description](../docs/testing.md#promises-of-an-api) no test asks for |
| `lib/` | What the scripts share |
