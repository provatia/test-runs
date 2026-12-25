/**
 * Fails when the TypeScript of the repository holds a name that nothing uses:
 *
 * - an export of a module that no other module names, unless the manifest of
 *   its npm package exports the module, or the export is a type that its own
 *   module uses, or a story, which Storybook reads;
 * - a string of a locale that no module shows, tests left out;
 * - a class of a stylesheet that no module holds.
 *
 * It reads words and not types, so a name also used for something else
 * escapes it.
 */
import {
  type Finding,
  placeOf,
  report,
  type RepositoryFile,
  repositoryFiles,
} from "./lib/workspace.ts";

/** The modules whose exports Storybook reads, each as a story. */
const STORIES = /\.stories\.tsx?$/;

/** The names `file` declares where `pattern` finds its first group. */
function declared(
  file: RepositoryFile,
  pattern: RegExp,
): { readonly name: string; readonly place: string }[] {
  return Array.from(file.text.matchAll(pattern), ({ index, 1: name = "" }) => ({
    name,
    place: placeOf(file, index),
  }));
}

/**
 * The names `files` declare and nothing uses, where `entries` are the paths
 * of the modules that the packages' manifests export.
 */
export function unusedNames(
  files: readonly RepositoryFile[],
  entries: ReadonlySet<string>,
): Finding[] {
  const modules = files.filter(({ path }) => /\.tsx?$/.test(path));
  const sources = modules.filter(
    ({ path }) => !entries.has(path) && !STORIES.test(path),
  );
  // How many modules write each word, and which words the sources of the npm
  // packages outside the locales write.
  const writers = new Map<string, number>();
  const shown = new Set<string>();
  for (const { path, text } of modules) {
    const isShown = /^packages\/[^/]+\/src\/(?!locales\/)/.test(path);
    for (const word of new Set(text.match(/[\w-]+/g))) {
      writers.set(word, (writers.get(word) ?? 0) + 1);
      if (isShown) {
        shown.add(word);
      }
    }
  }
  // A string named after a value of an API is read by that value.
  for (const { path, text } of files) {
    if (path.endsWith("/openapi.json")) {
      for (const [, value = ""] of text.matchAll(/"(\w+)"/g)) {
        shown.add(value);
      }
    }
  }
  const unused = [
    ...sources.flatMap((file) => [
      ...declared(
        file,
        /^export (?:abstract |async )?(?:class|const|enum|function\*?) (\w+)/gm,
      ).filter(({ name }) => writers.get(name) === 1),
      ...declared(file, /^export (?:interface|type) (\w+)/gm).filter(
        ({ name }) =>
          writers.get(name) === 1 &&
          file.text.match(new RegExp(`\\b${name}\\b`, "g"))?.length === 1,
      ),
    ]),
    ...files
      .filter(({ path }) =>
        /\/src\/locales\/(?:[\w-]+\/)*english\.ts$/.test(path),
      )
      .flatMap((file) => declared(file, /^ +([a-z]\w*)(?=:|\()/gm))
      .filter(({ name }) => !shown.has(name)),
    ...files
      .filter(({ path }) => path.endsWith(".css"))
      .flatMap((file) =>
        declared(file, /(?<=^[^{}:]*)\.([a-z][\w-]*)(?=[^;{}]*\{)/gm),
      )
      .filter(({ name }) => !shown.has(name)),
  ];
  return unused.map(({ name, place }) => ({
    place,
    message: `nothing uses ${name}`,
  }));
}

if (import.meta.main) {
  const entries = repositoryFiles(/^packages\/[^/]+\/package\.json$/).flatMap(
    ({ path, text }) => {
      const { exports = {} } = JSON.parse(text) as { exports?: object };
      const source = path.replace("package.json", "src/");
      return Array.from(
        JSON.stringify(exports).matchAll(/"\.\/dist\/([^"]+?)\.(?:d\.ts|js)"/g),
        ([, module = ""]) => `${source}${module}.ts`,
      );
    },
  );
  report(
    unusedNames(
      repositoryFiles(/^packages\/.+\.css$|\.tsx?$|\/openapi\.json$/),
      new Set(entries),
    ),
  );
}
