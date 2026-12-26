# Security policy

How to report a vulnerability in Provatia, within how many days a flaw in a dependency is mended, and which flaws matter most.

## Reporting a vulnerability

Report a suspected vulnerability privately, by email to [security@provatia.com](mailto:security@provatia.com), and never in a public issue.

A report states the affected component (the kernel, the player, the LTI tool, the assessment platform, or a library), the version or commit, the steps that reproduce the problem, and its effect.

## Supported versions

Fixes are made to the latest release. [Releasing](docs/releasing.md#release-state) states whether one exists.

## Flaws in dependencies

A known flaw in a crate, an npm package, or an image that Provatia ships or builds with is mended within these days of the publication of its advisory, by the severity the advisory states:

| Severity | Days |
|---|---|
| Critical | 7 |
| High, or none stated | 30 |
| Any other | 90 |

A flaw is mended once the main branch no longer holds the version concerned, and, from the first [release](docs/releasing.md#release-state) on, once a release without it is out. Where the dependency has no mended version, the days stay the same, and one of these mends the flaw:

- the dependency is replaced, removed, or patched;
- the reason why Provatia never reaches the flawed code stands beside the advisory's identifier in the list of those ignored, `deny.toml` for crates and `pnpm-workspace.yaml` for npm packages.

`cargo deny check` and `pnpm audit` look for published advisories on each change of the dependencies and once a day ([`dependencies.yml`](.github/workflows/dependencies.yml)). They read the crates and the npm packages; for the images and the Rust toolchain, Dependabot proposes each new version once a week. The executables of the images hold the toolchain's musl, whose flaws the Rust project [patches](https://github.com/rust-lang/rust/blob/stable/src/ci/docker/scripts/musl.sh) without another version number, so a scanner that reads the [software bill of materials](docs/installing.md#images-of-your-own-registry) of an image names flaws that are mended in it.

## Flaws of particular concern

- exposing a correct response to a candidate before the delivery's review policy allows it;
- letting a candidate change their time or their outcomes;
- letting one tenant read or change another tenant's data;
- letting the code of a portable custom interaction reach the candidate session token or the host page.

The [threat model](docs/threat-model.md) breaks each into threats.
