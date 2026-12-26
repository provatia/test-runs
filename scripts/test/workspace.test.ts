import { spawnSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { expect, onTestFinished, test } from "vitest";

import {
  outputOf,
  repositoryFiles,
  repositoryPaths,
  ROOT,
} from "../lib/workspace.ts";

test("a script that reports a finding prints it and fails", () => {
  const { status, stderr } = spawnSync(
    process.execPath,
    [
      "--input-type=module",
      "--eval",
      `import { report } from "./scripts/lib/workspace.ts";
       report([{ place: "a.md:1", message: "leads nowhere" }]);`,
    ],
    { cwd: ROOT, encoding: "utf8" },
  );
  expect([status, stderr]).toEqual([1, "a.md:1: leads nowhere\n"]);
});

test("a check of no file fails", () => {
  expect(() => repositoryFiles(/^nowhere\//)).toThrow(
    "no file of the repository",
  );
});

test("a file counts once it is written and until it is deleted, whatever git was told", () => {
  const root = mkdtempSync(join(tmpdir(), "provatia-workspace-"));
  onTestFinished(() => rmSync(root, { recursive: true }));
  for (const path of ["kept", "deleted", ".gitignore"]) {
    writeFileSync(join(root, path), "ignored\n");
  }
  outputOf("git", ["init", "--quiet"], root);
  outputOf("git", ["add", "."], root);
  rmSync(join(root, "deleted"));
  writeFileSync(join(root, "new"), "");
  writeFileSync(join(root, "ignored"), "");
  expect(repositoryPaths(root)).toEqual([".gitignore", "kept", "new"]);
});
