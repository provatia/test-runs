/**
 * The manifest Vite writes of a bundle, and the chunks a browser downloads
 * to run one of them.
 */
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";

/** A chunk of a bundle, as Vite's manifest describes it. */
export interface Chunk {
  readonly file: string;
  readonly isEntry?: boolean;
  /** Whether the chunk is loaded only by a dynamic `import()`. */
  readonly isDynamicEntry?: boolean;
  readonly imports?: readonly string[];
  readonly dynamicImports?: readonly string[];
  /** The stylesheets that load with the chunk. */
  readonly css?: readonly string[];
}

/** The chunks of a bundle, by key, as Vite's manifest lists them. */
export type Manifest = Readonly<Record<string, Chunk>>;

/**
 * The manifest of the bundle `vite build` writes to `directory`, at `path`
 * within it.
 */
export function bundleManifest(
  directory: URL,
  path = ".vite/manifest.json",
): Manifest {
  return JSON.parse(readFileSync(new URL(path, directory), "utf8")) as Manifest;
}

/** The chunk `key` of `manifest`. */
export function chunk(manifest: Manifest, key: string): Chunk {
  const found = manifest[key];
  if (found === undefined) {
    throw new Error(`the manifest has no chunk ${key}`);
  }
  return found;
}

/** `key` and the chunks of `manifest` it imports statically, directly or not. */
export function staticImportClosure(
  manifest: Manifest,
  key: string,
  into = new Set<string>(),
): Set<string> {
  if (!into.has(key)) {
    into.add(key);
    for (const imported of chunk(manifest, key).imports ?? []) {
      staticImportClosure(manifest, imported, into);
    }
  }
  return into;
}

/**
 * The entry chunks of `manifest`, of which it has one at least, and those
 * they import statically.
 */
export function initialChunks(manifest: Manifest): Set<string> {
  const initial = new Set<string>();
  for (const key of Object.keys(manifest)) {
    if (chunk(manifest, key).isEntry === true) {
      staticImportClosure(manifest, key, initial);
    }
  }
  if (initial.size === 0) {
    throw new Error("the manifest has no entry");
  }
  return initial;
}

/** The file of `late-parts.ts`, written after Vite has listed the others. */
const LATE_PARTS_FILE = /late-parts-[\w-]{8}\.js/g;

/**
 * The bundle's file `text` with the hash in the name of each file of
 * `manifest`, and of the one of its late parts, replaced by one of the same
 * length that the rest of the name gives: a change of another file changes
 * that file's hash, and the few bytes `text` takes compressed with it, which
 * are no code added to `text`.
 */
export function withSettledNames(text: string, manifest: Manifest): string {
  const files = new Set([
    ...Object.values(manifest).flatMap(({ file, css = [] }) => [file, ...css]),
    ...(text.match(LATE_PARTS_FILE) ?? []),
  ]);
  let settled = text;
  for (const file of files) {
    const [, name = "", hash, type = ""] =
      /^(.*-)([\w-]{8})(\.\w+)$/.exec(file) ?? [];
    if (hash !== undefined) {
      const digest = createHash("sha256").update(name + type);
      settled = settled.replaceAll(
        `${name}${hash}${type}`.replace(/^.*\//, ""),
        `${name}${digest.digest("base64url").slice(0, 8)}${type}`.replace(
          /^.*\//,
          "",
        ),
      );
    }
  }
  return settled;
}
