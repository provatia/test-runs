/**
 * Builds the release artefacts of the current version into
 * `target/release-artifacts/<version>/`:
 *
 * - `provatia-kernel-<version>-<target>.tar.gz`,
 *   `provatia-lti-tool-<version>-<target>.tar.gz`, and
 *   `provatia-platform-<version>-<target>.tar.gz`, each holding one binary
 *   built in release mode for the host's target, the licence, and the
 *   notices of the crates it is built from;
 * - `provatia-kernel-<version>-<platform>.oci.tar`,
 *   `provatia-lti-tool-<version>-<platform>.oci.tar`, and
 *   `provatia-platform-<version>-<platform>.oci.tar`, the images of the root
 *   `Dockerfile`'s targets `kernel`, `lti-tool`, and `platform` as OCI image
 *   layout archives, built for the Docker server's platform;
 * - one tarball per npm package, as `pnpm pack` makes it;
 * - `provatia-<name>-<version>.cdx.json`, the software bill of materials of
 *   each executable and of each npm package;
 * - `SHA256SUMS`, the checksum of every other file.
 *
 * Fails before building anything if the crates and packages do not all carry
 * the same version, if the host's target is not one of the targets
 * `deny.toml` lists, or while another build is at work in the checkout. The
 * artefacts are written beside those of an earlier build, which stay until
 * the new ones are complete. `docs/releasing.md` describes the release process.
 *
 * Usage: `node scripts/build-release.ts`
 */
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  copyFileSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  renameSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { basename, join } from "node:path";
import { DatabaseSync } from "node:sqlite";

import { billOfMaterials } from "./lib/bill-of-materials.ts";
import { outputOf, read, repositoryFiles, ROOT } from "./lib/workspace.ts";

/** The services released, `provatia-<name>`, each a target of `Dockerfile`. */
const SERVICES = ["kernel", "lti-tool", "platform"];

/**
 * Timeout of a build, `cargo build --release` from a clean target directory
 * or `pnpm --recursive build`, in milliseconds: 1 h.
 */
const BUILD_TIMEOUT_MILLISECONDS = 3_600_000;

/**
 * Runs the build `command` with `args` in the root, printing to the
 * terminal, and fails after {@link BUILD_TIMEOUT_MILLISECONDS}.
 */
function build(command: string, args: string[]): void {
  execFileSync(command, args, {
    cwd: ROOT,
    stdio: ["ignore", "inherit", "inherit"],
    timeout: BUILD_TIMEOUT_MILLISECONDS,
  });
}

/** The version of the crates, which every npm package carries too. */
function sharedVersion(): string {
  const version = /^version = "(.+)"$/m.exec(read("Cargo.toml"))?.[1] ?? "";
  for (const { path, text } of repositoryFiles(
    /^packages\/[^/]+\/package\.json$/,
  )) {
    if ((JSON.parse(text) as { version: string }).version !== version) {
      throw new Error(`${path} does not carry the version ${version}`);
    }
  }
  return version;
}

/** The host's target, whose dependencies `cargo deny` checks. */
function hostTarget(): string {
  const target = outputOf("rustc", ["--print", "host-tuple"]).trim();
  if (!read("deny.toml").includes(`"${target}"`)) {
    throw new Error(`deny.toml does not list the host's target, ${target}`);
  }
  return target;
}

/** The platform of the Docker server, written `os/architecture`. */
function dockerPlatform(): string {
  return outputOf("docker", [
    "version",
    "--format",
    "{{.Server.Os}}/{{.Server.Arch}}",
  ]).trim();
}

/**
 * Keeps every other build out of this checkout until the lock it returns is
 * closed, since each empties what another reads: the directories below, and
 * those that Vite writes in `packages/`. It is the lock of a SQLite database,
 * which the system gives up with the process, however that ends.
 */
function lockCheckout(): DatabaseSync {
  mkdirSync(join(ROOT, "target"), { recursive: true });
  const lock = new DatabaseSync(join(ROOT, "target", "release-build.lock"));
  try {
    lock.exec("BEGIN EXCLUSIVE");
  } catch (error) {
    throw new Error(
      "another release build is at work in this checkout: wait until it has ended",
      { cause: error },
    );
  }
  return lock;
}

const version = sharedVersion();
const target = hostTarget();
const platform = dockerPlatform();
const lock = lockCheckout();
const finished = join(ROOT, "target", "release-artifacts", version);
const output = `${finished}.partial`;
rmSync(output, { recursive: true, force: true });
mkdirSync(output, { recursive: true });

build("cargo", [
  "build",
  "--release",
  "--locked",
  ...SERVICES.flatMap((service) => ["--bin", `provatia-${service}`]),
]);
for (const service of SERVICES) {
  const name = `provatia-${service}`;
  const directory = join(ROOT, "target", "release-contents", name);
  rmSync(directory, { recursive: true, force: true });
  mkdirSync(directory, { recursive: true });
  for (const file of ["LICENSE", join("target", "release", name)]) {
    copyFileSync(join(ROOT, file), join(directory, basename(file)));
  }
  writeFileSync(
    join(directory, "third-party-notices.txt"),
    outputOf("sh", [join(ROOT, "scripts", "crate-notices.sh"), name]),
  );
  // The crates of the notices, those of the workspace beside them.
  const tree = outputOf("cargo", [
    "tree",
    "--locked",
    "--edges=normal,no-proc-macro",
    "--prefix=none",
    "--no-dedupe",
    "--format={p}|{l}",
    `--package=${name}`,
  ]);
  writeFileSync(
    join(output, `${name}-${version}.cdx.json`),
    `${JSON.stringify(billOfMaterials(name, version, tree), null, 2)}\n`,
  );
  outputOf("tar", [
    "--create",
    "--gzip",
    "--file",
    join(output, `${name}-${version}-${target}.tar.gz`),
    "--directory",
    directory,
    ".",
  ]);
}

build("pnpm", ["--recursive", "build"]);
for (const service of SERVICES) {
  const name = `provatia-${service}`;
  const archive = `${name}-${version}-${platform.replace("/", "-")}.oci.tar`;
  build("docker", [
    "buildx",
    "build",
    "--platform",
    platform,
    "--target",
    service,
    "--tag",
    `${name}:${version}`,
    "--output",
    `type=oci,dest=${join(output, archive)}`,
    ".",
  ]);
}
build("pnpm", [
  "--recursive",
  "--filter",
  "./packages/*",
  "pack",
  "--pack-destination",
  output,
]);
build("pnpm", [
  "sbom",
  "--sbom-format=cyclonedx",
  "--sbom-spec-version=1.6",
  "--prod",
  "--split",
  "--filter=./packages/*",
  `--out=${join(output, "%s-%v.cdx.json")}`,
]);

const artifacts = readdirSync(output).sort();
const checksums = artifacts.map((file) => {
  const digest = createHash("sha256")
    .update(readFileSync(join(output, file)))
    .digest("hex");
  return `${digest}  ${file}\n`;
});
writeFileSync(join(output, "SHA256SUMS"), checksums.join(""));
rmSync(finished, { recursive: true, force: true });
renameSync(output, finished);
lock.close();
console.log(`Release artefacts of ${version} in ${finished}:`);
for (const file of [...artifacts, "SHA256SUMS"]) {
  console.log(`  ${file}`);
}
