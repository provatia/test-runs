/**
 * The stories and documentation pages of a gallery Storybook built, read
 * from its index, which the gallery's Playwright tests run over.
 */
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

/**
 * A story or a documentation page of a built gallery, as its index lists
 * it.
 */
export interface GalleryEntry {
  /** The identifier, such as `shell-navigation--disabled`. */
  readonly id: string;
  /** The title of the component's entry, such as `Shell/Navigation`. */
  readonly title: string;
  /** The name, such as `Disabled`, or `Docs` for a documentation page. */
  readonly name: string;
}

/** The entries of a built gallery, by kind. */
export interface BuiltGallery {
  readonly stories: readonly GalleryEntry[];
  /** One for each component. */
  readonly documentationPages: readonly GalleryEntry[];
}

/** The paths of the files of `source`, a file or a directory. */
function filesOf(source: URL): string[] {
  const path = fileURLToPath(source);
  return statSync(path).isDirectory()
    ? readdirSync(path, { recursive: true, withFileTypes: true })
        .filter((entry) => entry.isFile())
        .map((entry) => join(entry.parentPath, entry.name))
    : [path];
}

/**
 * The entries of the gallery whose index is `index`. A file of `sources`,
 * what the gallery is built from, changed after the gallery was built
 * fails the tests, which would otherwise show the stories of the earlier
 * build; the error names `build`, the command that builds it again.
 */
export function builtGallery(
  index: URL,
  sources: readonly URL[],
  build: string,
): BuiltGallery {
  const built = statSync(index).mtimeMs;
  const changed = sources
    .flatMap(filesOf)
    .find((path) => statSync(path).mtimeMs > built);
  if (changed !== undefined) {
    throw new Error(
      `${changed} changed after the gallery was built; run ${build}`,
    );
  }
  const entries = Object.values(
    (
      JSON.parse(readFileSync(index, "utf8")) as {
        entries: Record<string, GalleryEntry & { type: "story" | "docs" }>;
      }
    ).entries,
  );
  const entriesOf = (type: "story" | "docs"): GalleryEntry[] =>
    entries
      .filter((entry) => entry.type === type)
      .map(({ id, title, name }) => ({ id, title, name }));
  return {
    stories: entriesOf("story"),
    documentationPages: entriesOf("docs"),
  };
}
