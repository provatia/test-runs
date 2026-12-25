/** The repository as the scripts read it, and how its checks end. */
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

/** The repository's root directory. */
export const ROOT = fileURLToPath(new URL("../..", import.meta.url));

/** Maximum output of a command a script runs: 64 MiB. */
const MAX_OUTPUT_BYTES = 64 * 1024 * 1024;

/** Timeout of a command that builds nothing, such as `git`. */
const COMMAND_TIMEOUT_MILLISECONDS = 120_000;

/** A file git tracks: its path from the repository's root, and its text. */
export interface TrackedFile {
  readonly path: string;
  readonly text: string;
}

/** A rule broken, and where: `<path>:<line>`, or what else it is about. */
export interface Finding {
  readonly place: string;
  readonly message: string;
}

/** What `command` prints, run in the repository's root. */
export function outputOf(command: string, args: readonly string[]): string {
  return execFileSync(command, args, {
    cwd: ROOT,
    encoding: "utf8",
    maxBuffer: MAX_OUTPUT_BYTES,
    stdio: ["ignore", "pipe", "inherit"],
    timeout: COMMAND_TIMEOUT_MILLISECONDS,
  });
}

/** The paths of the files git tracks, from the repository's root. */
export function trackedPaths(): string[] {
  return outputOf("git", ["ls-files", "-z"])
    .split("\0")
    .filter((path) => path !== "");
}

/** The text of the file at `path`, from the repository's root. */
export function read(path: string): string {
  return readFileSync(join(ROOT, path), "utf8");
}

/** The tracked files whose path matches `pattern`. */
export function trackedFiles(pattern: RegExp): TrackedFile[] {
  const paths = trackedPaths().filter((path) => pattern.test(path));
  // A check of no file finds nothing, whatever it checks.
  if (paths.length === 0) {
    throw new Error(`no tracked file matches ${String(pattern)}`);
  }
  return paths.map((path) => ({ path, text: read(path) }));
}

/** The place in `file` of the character at `index`. */
export function placeOf({ path, text }: TrackedFile, index: number): string {
  return `${path}:${String(text.slice(0, index).split("\n").length)}`;
}

/** `text` with what `pattern` matches blanked, so that each place in it stays. */
export function without(pattern: RegExp, text: string): string {
  return text.replace(pattern, (match) => match.replace(/\S/g, " "));
}

/** Prints `findings`, and fails the script when there is one. */
export function report(findings: readonly Finding[]): void {
  for (const { place, message } of findings) {
    console.error(`${place}: ${message}`);
  }
  if (findings.length > 0) {
    process.exitCode = 1;
  }
}
