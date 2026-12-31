/** Content packages as the kernel imports them. */
import { execFileSync } from "node:child_process";
import {
  cpSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

import { testCatEngineUrl } from "./environment.ts";

/** Timeout of `zip` archiving a package of 300 items. */
const ZIP_TIMEOUT_MILLISECONDS = 30_000;

/**
 * The longest archive `zip` may write, the 128 MiB the kernel accepts as a
 * package (`specs/kernel/content-repository` "Package size").
 */
const MAX_ARCHIVE_BYTES = 128 * 1024 * 1024;

/**
 * The address of the test CAT engine that the repository's adaptive tests
 * name, its default one.
 */
const NAMED_CAT_ENGINE = "http://127.0.0.1:7310/";

/** The files of `directory` as a zip archive. */
function zip(directory: string): Uint8Array<ArrayBuffer> {
  return new Uint8Array(
    execFileSync("zip", ["-q", "-r", "-", "."], {
      cwd: directory,
      timeout: ZIP_TIMEOUT_MILLISECONDS,
      maxBuffer: MAX_ARCHIVE_BYTES,
    }),
  );
}

/**
 * The content package in `directory`, as a zip archive. A test that names
 * the test CAT engine names in it the engine of this run, at
 * {@link testCatEngineUrl}, so that runs at once each reach their own.
 */
export function packageArchive(
  directory: string | URL,
): Uint8Array<ArrayBuffer> {
  const root =
    typeof directory === "string" ? directory : fileURLToPath(directory);
  const naming = readdirSync(root, {
    recursive: true,
    encoding: "utf8",
  }).filter(
    (file) =>
      file.endsWith(".xml") &&
      readFileSync(join(root, file), "utf8").includes(NAMED_CAT_ENGINE),
  );
  if (naming.length === 0) {
    return zip(root);
  }
  const copy = mkdtempSync(join(tmpdir(), "provatia-package-"));
  try {
    cpSync(root, copy, { recursive: true });
    const engine = testCatEngineUrl();
    for (const file of naming) {
      const path = join(copy, file);
      writeFileSync(
        path,
        readFileSync(path, "utf8").replaceAll(NAMED_CAT_ENGINE, engine),
      );
    }
    return zip(copy);
  } finally {
    rmSync(copy, { recursive: true, force: true });
  }
}
