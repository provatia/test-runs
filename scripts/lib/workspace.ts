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

/** A file of the repository: its path from the root, and its text. */
export interface RepositoryFile {
  readonly path: string;
  readonly text: string;
}

/** A rule broken, and where: `<path>:<line>`, or what else it is about. */
export interface Finding {
  readonly place: string;
  readonly message: string;
}

/** What `command` prints, run in the repository's root, or in `directory`. */
export function outputOf(
  command: string,
  args: readonly string[],
  directory = ROOT,
): string {
  return execFileSync(command, args, {
    cwd: directory,
    encoding: "utf8",
    maxBuffer: MAX_OUTPUT_BYTES,
    stdio: ["ignore", "pipe", "inherit"],
    timeout: COMMAND_TIMEOUT_MILLISECONDS,
  });
}

/**
 * The paths of the files of the repository at `root`, from there, in order:
 * each that stands in the working tree and that git does not ignore, whether
 * or not it has been told of the file, so that a check sees what its author
 * sees.
 */
export function repositoryPaths(root = ROOT): string[] {
  const listed = (...options: string[]) =>
    outputOf("git", ["ls-files", "-z", ...options], root)
      .split("\0")
      .slice(0, -1);
  const deleted = new Set(listed("--deleted"));
  return listed("--cached", "--others", "--exclude-standard")
    .filter((path) => !deleted.has(path))
    .toSorted();
}

/** The text of the file at `path`, from the repository's root. */
export function read(path: string): string {
  return readFileSync(join(ROOT, path), "utf8");
}

/** The files of the repository whose path matches `pattern`. */
export function repositoryFiles(pattern: RegExp): RepositoryFile[] {
  const paths = repositoryPaths().filter((path) => pattern.test(path));
  // A check of no file finds nothing, whatever it checks.
  if (paths.length === 0) {
    throw new Error(`no file of the repository matches ${String(pattern)}`);
  }
  return paths.map((path) => ({ path, text: read(path) }));
}

/** The place in `file` of the character at `index`. */
export function placeOf({ path, text }: RepositoryFile, index: number): string {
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
