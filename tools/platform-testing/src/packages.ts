/**
 * Content packages of the repository with their documents edited, for the
 * tests that need a test or an item to differ.
 */
import {
  cpSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { packageArchive } from "@provatia/kernel-testing/package-archive";

/** A change of a file of a package. */
export interface PackageEdit {
  /** The file's path in the package. */
  readonly path: string;
  /** What is replaced, wherever the file holds it. */
  readonly from: string | RegExp;
  readonly to: string;
}

/**
 * The archive of the package of `content/` named `name`, with `edits` made;
 * throws when a file does not hold what is to be replaced.
 */
export function editedPackage(
  name: string,
  edits: readonly PackageEdit[],
): Uint8Array<ArrayBuffer> {
  const directory = mkdtempSync(join(tmpdir(), "provatia-package-"));
  try {
    cpSync(new URL(`../../../content/${name}/`, import.meta.url), directory, {
      recursive: true,
    });
    for (const { path, from, to } of edits) {
      const file = join(directory, path);
      const text = readFileSync(file, "utf8");
      const edited = text.replaceAll(from, to);
      if (edited === text) {
        throw new Error(`${path} holds no ${String(from)}`);
      }
      writeFileSync(file, edited);
    }
    return packageArchive(directory);
  } finally {
    rmSync(directory, { recursive: true });
  }
}
