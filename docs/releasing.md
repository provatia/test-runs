# Releasing

How Provatia is versioned, what a release may change in each surface clients depend on, and how a release is built, checked, and tagged. A release is an annotated git tag and a set of built artefacts; nothing is published to a package registry or an image registry.

## Commands

| Command | Does |
|---|---|
| `pnpm build-release` | Writes the artefacts of the current version to `target/release-artifacts/<version>/`. Fails before building anything if the crates and packages do not share [one version](#one-version), if the host's target is not one `deny.toml` lists, or while another build is at work in the checkout. A build that fails leaves the artefacts of an earlier one as they were. Needs jq, and for the images Docker with Buildx and containerd's image store, which `docker info` shows as `driver-type: io.containerd.snapshotter.v1` |

## Artefacts

| Artefact | Holds |
|---|---|
| `provatia-kernel-<version>-<target>.tar.gz` | The kernel binary, built in release mode for the host's target, one of those `deny.toml` lists, with its licence, the [notices](#licences) of what it is built from, and its software bill of materials |
| `provatia-lti-tool-<version>-<target>.tar.gz` | The LTI tool binary, likewise |
| `provatia-platform-<version>-<target>.tar.gz` | The assessment platform binary, likewise |
| `provatia-kernel-<version>-<platform>.oci.tar` | The kernel's [release image](installing.md#images-of-your-own-registry), the root `Dockerfile`'s target `kernel` tagged `provatia-kernel:<version>`, as an OCI image layout archive built for the Docker server's platform, such as `linux-amd64`; `docker load --input` loads it |
| `provatia-lti-tool-<version>-<platform>.oci.tar` | The LTI tool's image, its target `lti-tool` tagged `provatia-lti-tool:<version>`, likewise |
| `provatia-platform-<version>-<platform>.oci.tar` | The [assessment platform's image](installing.md#images-of-your-own-registry), its target `platform` tagged `provatia-platform:<version>`, likewise |
| `provatia-<package>-<version>.tgz` | Each npm package with what its build writes, as `pnpm pack` makes it: for the player and both interfaces, the bundle that a service serves |
| `provatia-<name>-<version>.cdx.json` | The software bill of materials of each executable and npm package, in the CycloneDX 1.6 form: what it is built from, with versions and licences. An image holds that of its own executable, which names musl and the certificate authorities too, in `/usr/share/doc/provatia-<name>/`; what the bundles it serves are built from stands in those of their packages |
| `SHA256SUMS` | The SHA-256 checksum of every other file |

## Release state

Nothing is released. Every crate and npm package is marked private, so a registry refuses it.

Open before the first release: the questions to a lawyer under [Licences](#licences), and, under [Making a release](#making-a-release), every budget measured on the state to release and the saved sessions that every later release restores. [`baseline.md`](../performance/baseline.md) holds the times of 30 December 2026, measured on one computer; a national examination, and the servers that would hold it, nobody has tried.

## Licences

The [README](../README.md#licence) says which part carries which licence. What carries Apache-2.0 depends on nothing under AGPL-3.0, its tests aside; `pnpm check-licences` fails otherwise.

Each executable is released with `third-party-notices.txt`, which `scripts/executable-notices.sh` writes: the licences and notices of the crates it is built from, whether a file of theirs holds them or a comment of a source, that of musl, and where the source of the certificate authorities is. Beside it, `rust-standard-library.html` holds those of the standard library. Each bundle for browsers is released with `third-party-notices.md`, which Vite writes, and beside it the licence of what the bundle holds and Vite does not see: a font; in `requirejs-MIT.txt` RequireJS, which the frame of a portable custom interaction runs; and in `temml-and-mathlive-notices.txt` what these two packages have taken from others. An image holds them in `/usr/share/doc/`; that of the assessment platform holds there too the SIL Open Font License 1.1 of the fonts it draws score reports in, `OFL-Noto.txt` and `OFL-Noto-CJK.txt`, which stand too beside the fonts, unmodified, in `/usr/share/provatia-platform/fonts/`.

Before the first release, a lawyer reads:

| What | The question |
|---|---|
| The division of the licences above | Whether it holds |
| The agreement that a contributor from outside the team signs, which is still to be written | What it must say, so that their work can be released under the licences above |
| The `allow` list of `deny.toml`, and the notices above | Whether a released executable or bundle may carry these licences from its dependencies, and the notices meet their conditions |
| What the Rust toolchain links into each executable of an image and no notice names: LLVM's `libunwind`, under Apache-2.0 with the LLVM exception, and GCC's `crtbegin.o` and `crtend.o`, under GPL-3.0 with the GCC Runtime Library Exception 3.1 | Whether the two exceptions free an executable from naming them |
| Mozilla's certificate authorities, under MPL-2.0, which each image holds as Alpine Linux gives them | Whether the address of their source, which the notices give, meets Section 3.2 of the licence |
| `temml-and-mathlive-notices.txt`, written by hand from the comments in the code of both packages: KaTeX, mhchem, the physics package, and two functions of React | Whether it meets the conditions of their licences |
| The style values of `later-shared-css.ts` and `shared-css.ts` in `packages/player-components/src/content/`, from Section 2 of the QTI shared vocabulary | Whether they need more than the licence of the 1EdTech specification |
| The passages quoted from the standards, most of them 1EdTech's: a sentence or a few for each reading of `conformance/interpretations.md`, and for each source of the information model that a fixture of `conformance/fixtures/` cites | Whether the licences of the standards allow this much to be quoted |
| What an [operator tells its customers](data-protection.md#what-an-operator-tells-its-customers) | Which of its answers need an agreement, and whether its customers may name a test after a testing programme |
| The names of the testing programmes, as their owners give them, in the directories, sheets, and matrix of `programmes/`: SKD CPNS, PPPK, UTBK SNBT, TKA SMA/MA and SMK/MAK, TKA SD/MI and SMP/MTs, TOEFL ITP, IELTS Academic, TOEFL iBT, Seleksi Kedinasan, SKB CPNS, SIMAK UI, TBS LPDP, UKBI Adaptif, JFT-Basic, JLPT, EPS-TOPIK, TOEIC, PTE Academic, IELTS General Training, and IELTS for UKVI | Whether Provatia may use them so |
| The names of the [test templates](../programmes/README.md#test-templates), which the staff interface offers with the sentence "Provatia is not connected with the organisers of the original tests." They say what a test is for, such as "Entry to state universities: reasoning and literacy", and `programmes/templates.json` lists the marks that none of them holds. The titles of parts and sections, and the labels of scores, are those of the original test, such as "Penalaran Umum" | Whether the names, the titles, and the sentence keep clear of the owners' rights, whether the list of marks is whole, and whether a template may show the name of its testing programme |
| The fonts that the assessment platform's image holds and score reports embed subsets of: Noto Sans and Noto Sans Arabic, of the Noto Project Authors, and Noto Sans JP and Noto Sans KR, of Adobe, "Noto" being a trademark of Google | Whether the conditions of the SIL Open Font License 1.1 are met as [Dependencies](dependencies.md#in-the-services) says |
| The font of formulas, cut from Noto Sans Math of the Noto Project Authors, which each bundle for browsers holds within a script, with the licence beside it as `formulas-OFL.txt` | Whether the conditions of the SIL Open Font License 1.1 are met so |
| The fonts of KaTeX, of Design Science and the Khan Academy, which the staff interface's bundle holds unmodified, with the licence beside them as `katex-fonts-OFL.txt`; the repository they are built in gives the MIT License, and the notice within each font the SIL Open Font License 1.1 | Whether the conditions of the SIL Open Font License 1.1 are met so |

## One version

Every crate and npm package carries the same version, set in `Cargo.toml` under `[workspace.package]` and in each `packages/*/package.json`, numbered by Semantic Versioning 2.0.0. It is `0.0.0` until the first release.

## Compatibility

Before the first release there is no installed base to upgrade, so every surface changes whenever a better design is found, and migrations and the stored forms of attempt state and results are edited in place: each stored form stays at version 1, which the first release is the first to read.

| Surface | What a release may change, from the first release |
|---|---|
| HTTP API under `/v1` | Frozen. A release may add endpoints, optional request members, response members, event types, and error codes. A change that would make a working client fail is made under a new path prefix. Clients ignore response members and event types they do not know |
| Database schema and stored attempt state | Two consecutive releases of a service serve one database, so that instances are replaced one at a time, no attempt is interrupted (`specs/kernel/operations` "Upgrades without interrupting attempts"), and the earlier release serves again when an upgrade fails. A migration therefore only adds, as [Migrations](../crates/provatia-kernel/migrations/README.md) says, and a later one removes what no supported release uses. A stored form that the release before cannot read, or a kind of queued work that its workers do not know, is read by one release, and written from the next on |
| JSON the assessment platform stores in the form its API returns, such as the assembly of a test | It may gain an optional member. It never loses or renames one, since what customers have stored holds it |
| [Test templates](staff-guide.md#make-a-test-from-a-template) | It may add one, and change the parts, times, points, and scoring of one. It never drops or renames one, nor changes which outcomes its cohort scores name: an examination of a test made from it by an earlier release takes these scores, whose outcomes that test must have. Another form is another template |
| Crates and npm packages | Semantic Versioning, applied to their documented public items |
| The PostgreSQL that [an installation on one machine](installing.md#on-one-machine) runs | Its minor version, until `upgrade` can move the data. A server of the next major version opens neither that nor a [backup](operating.md#backup) of it (PostgreSQL 17 documentation, "Upgrading a PostgreSQL Cluster"). Dependabot proposes none |
| What that PostgreSQL and the proxy are started with | Anything, but its services also serve with that of the release before: `upgrade` replaces these two last, once the new services are ready. What a service needs more, the release before brings |

## Making a release

Two things that no job of CI does come before a release, on the current version, since what broke them since the last one shows only there:

- Measure the budgets, on a computer set up as [Measuring](../performance/README.md#measuring) says. `node performance/measure.ts --short` shows in 15 minutes that every check works, and `node performance/measure.ts` then takes about two hours. Commit the rows it writes to [`baseline.md`](../performance/baseline.md): each names its processor, and a budget met there says nothing of a slower one. Release nothing that misses a budget.
- Make a dry run: steps 3 and 4, without committing or tagging.

Before the first release, also commit saved sessions that together hold every member of the saved form, such as those that runtime fixtures leave halfway and at their end, with a test of `provatia-qti-runtime` that restores each and saves it unchanged. They guard the attempts open while an installation is upgraded, which every later release restores (`specs/qti/test-processing` "Saved and restored sessions").

Then make the release:

1. Set the new version where [One version](#one-version) says, then run `cargo build --workspace` to update `Cargo.lock`.
2. Commit the change as `Release <version>`.
3. Push it, and confirm that every job of CI passes. Then run `pnpm test-installation`, on Linux or in a virtual machine of it, which installs the images compiled as they are released: CI compiles them in less time.
4. Build the artefacts and check them:

   ```sh
   pnpm build-release
   (cd target/release-artifacts/<version> && shasum -a 256 -c SHA256SUMS)
   ```

5. Tag the release commit:

   ```sh
   git tag --annotate v<version> --message "Provatia <version>"
   ```

6. Push the tag:

   ```sh
   git push origin v<version>
   ```

7. Create the tag's release on GitHub, and attach the files of `target/release-artifacts/<version>/` to it.
