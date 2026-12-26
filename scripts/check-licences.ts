/**
 * Fails when a dependency that a released npm package bundles has a licence
 * outside the `allow` list of `deny.toml`, which `cargo deny` applies to the
 * crates; and when a crate or an npm package under Apache-2.0, which others
 * build into their own products, depends on one under another licence, or
 * has no `LICENSE` of its own, without which `pnpm pack` would take the
 * root's.
 */
import { existsSync } from "node:fs";
import { dirname, join, relative } from "node:path";

import {
  type Finding,
  outputOf,
  read,
  report,
  repositoryFiles,
  ROOT,
} from "./lib/workspace.ts";

/** The licence of what others build into their own products. */
const EMBEDDED = "Apache-2.0";

/** The packages `pnpm licenses list --json` lists under each licence. */
type Licensed = Readonly<Record<string, readonly { readonly name: string }[]>>;

/** A crate or an npm package of the workspace. */
interface Part {
  readonly name: string;
  readonly directory: string;
  readonly license: string;
  /** The names of what it needs outside its tests. */
  readonly dependencies: readonly string[];
}

/**
 * What is wrong with the `parts` that others embed: a dependency among
 * `parts` under another licence, or a directory without a `LICENSE`, which
 * `hasLicense` tells.
 */
export function boundaryFindings(
  parts: readonly Part[],
  hasLicense: (directory: string) => boolean,
): Finding[] {
  const licenses = new Map(parts.map(({ name, license }) => [name, license]));
  return parts
    .filter(({ license }) => license === EMBEDDED)
    .flatMap(({ directory, dependencies }) => [
      ...dependencies
        .filter((name) => (licenses.get(name) ?? EMBEDDED) !== EMBEDDED)
        .map((name) => ({
          place: directory,
          message: `it is under ${EMBEDDED} and depends on ${name}, which is not`,
        })),
      ...(hasLicense(directory)
        ? []
        : [{ place: directory, message: "it has no LICENSE" }]),
    ]);
}

/** The packages of `licensed` whose licence `allowed` lacks. */
export function licenseFindings(
  licensed: Licensed,
  allowed: ReadonlySet<string>,
): Finding[] {
  return (
    Object.entries(licensed)
      // An expression such as "(MIT OR Apache-2.0)" is read by a person, who
      // adds it to the list when one of its licences serves.
      .filter(([license]) => !allowed.has(license))
      .flatMap(([license, packages]) =>
        packages.map(({ name }) => ({
          place: name,
          message: `${license} is no licence of deny.toml's list`,
        })),
      )
  );
}

/** The output of `cargo metadata` that this check reads. */
interface Metadata {
  readonly packages: readonly {
    readonly name: string;
    readonly manifest_path: string;
    readonly license: string;
    readonly dependencies: readonly {
      readonly name: string;
      readonly kind: string | null;
    }[];
  }[];
}

if (import.meta.main) {
  const allowed = new Set(
    Array.from(
      (/^allow = \[([^\]]*)\]/m.exec(read("deny.toml"))?.[1] ?? "").matchAll(
        /"([^"]+)"/g,
      ),
      ([, license = ""]) => license,
    ),
  );
  const crates = (
    JSON.parse(
      outputOf("cargo", ["metadata", "--no-deps", "--format-version", "1"]),
    ) as Metadata
  ).packages.map(({ name, manifest_path, license, dependencies }): Part => ({
    name,
    directory: dirname(relative(ROOT, manifest_path)),
    license,
    dependencies: dependencies
      .filter(({ kind }) => kind !== "dev")
      .map((dependency) => dependency.name),
  }));
  const packages = repositoryFiles(/^packages\/[^/]+\/package\.json$/).map(
    ({ path, text }): Part => {
      const { name, license, dependencies } = JSON.parse(text) as {
        name: string;
        license: string;
        dependencies?: Record<string, string>;
      };
      return {
        name,
        directory: dirname(path),
        license,
        dependencies: Object.keys(dependencies ?? {}),
      };
    },
  );
  report([
    ...boundaryFindings([...crates, ...packages], (directory) =>
      existsSync(join(ROOT, directory, "LICENSE")),
    ),
    ...licenseFindings(
      JSON.parse(
        outputOf("pnpm", [
          "licenses",
          "list",
          "--json",
          "--prod",
          "--recursive",
        ]),
      ) as Licensed,
      allowed,
    ),
  ]);
}
