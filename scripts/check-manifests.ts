/**
 * Fails when the manifest of an npm package does not say what CI and a release
 * take from it: a package of the workspace that its code imports, which is then
 * found among the root's, while scripts/changed-parts.ts starts no test of that
 * code for its change; or that another manifest names a dependency too, whose
 * version then stands in the catalog of pnpm-workspace.yaml.
 */
import { dirname } from "node:path/posix";

import {
  type Finding,
  placeOf,
  report,
  type RepositoryFile,
  repositoryFiles,
} from "./lib/workspace.ts";

type Versions = Readonly<Record<string, string>>;

/** The manifest of an npm package, `path` from the repository's root. */
interface Manifest {
  readonly path: string;
  readonly name: string;
  readonly dependencies?: Versions;
  readonly devDependencies?: Versions;
}

/** A package of the workspace where code imports it, which is the first group. */
const IMPORT = /\b(?:from|import)[\s(]+["'](@provatia\/[\w-]+)/g;

/** What a package is built from, which whoever installs it needs as well. */
const BUILT = /^packages\/[^/]+\/(frame|src)\//;

/** The packages that `file` imports and its manifest of `manifests` leaves out. */
export function importFindings(
  file: RepositoryFile,
  manifests: readonly Manifest[],
): Finding[] {
  const manifestOf = (directory: string): Manifest =>
    manifests.find(({ path }) => dirname(path) === directory) ??
    manifestOf(dirname(directory));
  const { path, name, dependencies, devDependencies } = manifestOf(
    dirname(file.path),
  );
  const isBuilt = BUILT.test(file.path);
  const named = {
    [name]: "",
    ...dependencies,
    ...(!isBuilt && devDependencies),
  };
  return Array.from(file.text.matchAll(IMPORT))
    .filter(([, imported = ""]) => !(imported in named))
    .map(({ index, 1: imported = "" }) => ({
      place: placeOf(file, index),
      message: `${path} does not name ${imported} among its ${isBuilt ? "dependencies" : "dependencies or devDependencies"}`,
    }));
}

/**
 * The dependencies whose version one of `manifests` holds and another names
 * too, and those that a manifest takes from the catalog alone.
 */
export function versionFindings(manifests: readonly Manifest[]): Finding[] {
  const named = manifests.flatMap(({ path, dependencies, devDependencies }) =>
    Object.entries({ ...dependencies, ...devDependencies })
      .filter(([, version]) => !version.startsWith("workspace:"))
      .map(([name, version]) => ({ path, name, version })),
  );
  return named.flatMap(({ path, name, version }) => {
    const isShared = named.filter((other) => other.name === name).length > 1;
    if (isShared === (version === "catalog:")) {
      return [];
    }
    const message = isShared
      ? `another manifest names ${name} too, so its version belongs in the catalog`
      : `no other manifest names ${name}, so its version belongs here`;
    return [{ place: path, message }];
  });
}

if (import.meta.main) {
  const manifests = repositoryFiles(/(?:^|\/)package\.json$/).map(
    ({ path, text }) => ({ ...(JSON.parse(text) as Manifest), path }),
  );
  report([
    ...versionFindings(manifests),
    ...repositoryFiles(/\.(?:css|js|tsx?)$/).flatMap((file) =>
      importFindings(file, manifests),
    ),
  ]);
}
