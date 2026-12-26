import { execFileSync, spawn } from "node:child_process";
import { once } from "node:events";
import {
  cpSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";

import { expect, onTestFinished, test } from "vitest";

import { repositoryFiles, ROOT } from "../lib/workspace.ts";

test("the archive of each npm package holds what its build writes", () => {
  const without = repositoryFiles(/^packages\/[^/]+\/package\.json$/).filter(
    // Without `files`, `pnpm pack` takes the tests, and leaves out what git
    // ignores: the build.
    ({ text }) =>
      !(JSON.parse(text) as { files?: string[] }).files?.includes("dist"),
  );
  expect(without.map(({ path }) => path)).toEqual([]);
});

/** What stands in for each command of a build, in shell. */
const COMMANDS = {
  rustc: "echo host",
  cargo: `[ "$1" = build ] || { echo 'a v1.2.3 (/a)|Apache-2.0'; exit; }
mkdir -p target/release
for name in kernel lti-tool platform; do echo >"target/release/provatia-$name"; done`,
  docker: `[ "$1" = buildx ] || { echo linux/amd64; exit; }
for word; do case $word in type=oci,dest=*) echo >"\${word#*dest=}" ;; esac; done`,
  pnpm: "",
};

/** `pnpm` whose first build of the packages waits until `go-on` is there. */
const WAITING = `[ "$2" != build ] || ! mkdir at-work || { echo at work; until [ -e go-on ]; do sleep 0.02; done; }`;

/** The path of the version's artefacts in a repository of {@link repository}. */
const ARTIFACTS = "target/release-artifacts/1.2.3";

/** A repository of one package, whose build runs `commands` in their place. */
function repository(commands: Partial<typeof COMMANDS>): string {
  const root = mkdtempSync(join(tmpdir(), "provatia-release-"));
  onTestFinished(() => {
    rmSync(root, { recursive: true });
  });
  cpSync(join(ROOT, "scripts"), join(root, "scripts"), { recursive: true });
  for (const [path, text] of Object.entries({
    "Cargo.toml": 'version = "1.2.3"\n',
    "deny.toml": '"host"\n',
    LICENSE: "",
    "packages/a/package.json": '{ "version": "1.2.3" }\n',
    "scripts/crate-notices.sh": "",
    ...Object.fromEntries(
      Object.entries({ ...COMMANDS, ...commands }).map(([name, script]) => [
        `commands/${name}`,
        `#!/bin/sh\n${script}\n`,
      ]),
    ),
  })) {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), text, { mode: 0o755 });
  }
  execFileSync("git", ["init", "--quiet"], { cwd: root });
  return root;
}

/** Begins a build in `root`, which ends with the test at the latest. */
function begin(root: string) {
  const build = spawn(process.execPath, ["scripts/build-release.ts"], {
    cwd: root,
    // A process group of its own, which has what the build starts, too.
    detached: true,
    stdio: ["ignore", "pipe", "pipe"],
    env: { PATH: `${root}/commands:${process.env["PATH"] ?? ""}` },
  });
  const kill = () => {
    try {
      process.kill(-(build.pid ?? 0), "SIGKILL");
    } catch {
      // Nothing is left of the group.
    }
  };
  onTestFinished(kill);
  let errors = "";
  build.stderr.setEncoding("utf8").on("data", (text: string) => {
    errors += text;
  });
  const ended = once(build, "close").then(([status]) => ({
    status: status as number | null,
    errors,
  }));
  return { stdout: build.stdout, ended, kill };
}

test("a build that fails leaves the artefacts of an earlier one", async () => {
  const root = repository({ cargo: "echo no memory is left >&2\nexit 1" });
  mkdirSync(join(root, ARTIFACTS), { recursive: true });
  writeFileSync(join(root, ARTIFACTS, "SHA256SUMS"), "earlier");

  const { status, errors } = await begin(root).ended;

  expect(errors).toContain("no memory is left");
  expect(status).toBe(1);
  expect(readFileSync(join(root, ARTIFACTS, "SHA256SUMS"), "utf8")).toBe(
    "earlier",
  );
});

test("a build beside another is refused, and takes nothing from it", async () => {
  // The first waits at the packages, once it has the archives of the services.
  const root = repository({ pnpm: WAITING });
  const first = begin(root);
  await once(first.stdout, "data");

  const second = await begin(root).ended;

  expect(second.errors).toContain("another release build is at work");
  expect(second.status).toBe(1);
  writeFileSync(join(root, "go-on"), "");
  expect((await first.ended).status).toBe(0);
  // Three files of each service, and their checksums.
  expect(readdirSync(join(root, ARTIFACTS))).toHaveLength(10);
});

test("a build that was killed keeps no other out", async () => {
  const root = repository({ pnpm: WAITING });
  const killed = begin(root);
  await once(killed.stdout, "data");
  killed.kill();
  await killed.ended;

  expect((await begin(root).ended).status).toBe(0);
  expect(readdirSync(join(root, ARTIFACTS))).toHaveLength(10);
});
