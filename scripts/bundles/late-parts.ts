import { createHash } from "node:crypto";
import { posix } from "node:path";

/** What this reads and writes of a file of a bundle, as Rolldown gives it. */
export type Output =
  | { readonly type: "asset" }
  | {
      readonly type: "chunk";
      readonly fileName: string;
      readonly isEntry: boolean;
      readonly imports: readonly string[];
      readonly dynamicImports: readonly string[];
      code: string;
    };

/** The files of a bundle, by name. */
type Bundle = Readonly<Record<string, Output>>;

/**
 * The code that imports a part, by its place in `PARTS`, once a link has
 * brought each of its files, of which the part's own is the first. A link that
 * fails leaves nothing behind in WebKit, and the import takes what a link
 * brought without asking the network again, even where the answer said
 * `no-store`. A part that failed asks for its files again at the next try, but
 * not for those of a part already imported, which the page holds: without the
 * network it could not show that part again. Each link has a fragment of its
 * own, since Chromium and Firefox keep the failure of a link to the same URL.
 * Safari before 17 has no `modulepreload`, and tells nothing of a link of a
 * kind it lacks.
 */
const LOADING = `
const asked = new Map();
const held = new Set();
let count = 0;
const ask = (file) => {
  const link = document.createElement("link");
  link.rel = link.relList.supports("modulepreload") ? "modulepreload" : "preload";
  link.as = "script";
  link.crossOrigin = "";
  link.href = new URL(file + "#" + count++, import.meta.url).href;
  return new Promise((resolve, reject) => {
    link.onload = resolve;
    link.onerror = () => reject(new Error(file + " did not load"));
    document.head.append(link);
  }).finally(() => link.remove());
};
export const load = async (place) => {
  const files = PARTS[place];
  const needed = files.filter((file) => !held.has(file));
  try {
    await Promise.all(needed.map((file) => {
      if (!asked.has(file)) asked.set(file, ask(file));
      return asked.get(file);
    }));
    const part = await import(files[0]);
    for (const file of files) held.add(file);
    return part;
  } catch (error) {
    for (const file of needed) asked.delete(file);
    throw error;
  }
};
`;

/** Adds the chunk `file` and those it imports statically to `into`. */
function addWithImports(
  bundle: Bundle,
  file: string,
  into: Set<string>,
): Set<string> {
  const chunk = bundle[file];
  if (chunk?.type === "chunk" && !into.has(file)) {
    into.add(file);
    for (const imported of chunk.imports) {
      addWithImports(bundle, imported, into);
    }
  }
  return into;
}

/** The specifier by which a module at `from` imports the one below it at `to`. */
function specifier(from: string, to: string): string {
  return `./${posix.relative(posix.dirname(from), to)}`;
}

/**
 * Has every part of a build that needs a file beside its own, of those the
 * first load lacks, imported only once all of them have come. WebKit asks
 * again for a module whose import failed, but keeps the failure of one that
 * it imports until the page loads anew: a part imported as the network drops
 * would never load again. The files of each part, and the code that asks for
 * them, are in a file of their own, `late-parts`, which imports none, and
 * which the first load only names: of a part it holds a number, since the
 * digest in the name of each file is some bytes that no compression takes away.
 */
export const LATE_PARTS = {
  name: "provatia-late-parts",
  // Vite's own links ask for the files of a part, and wait for none.
  config: () => ({ build: { modulePreload: false } }),
  // The names of the chunks change with the code that loads them.
  augmentChunkHash: () => LOADING,
  generateBundle: {
    // After Vite has written the stylesheets of each part.
    order: "post" as const,
    handler(
      this: {
        emitFile: (file: {
          type: "asset";
          fileName: string;
          source: string;
        }) => string;
      },
      _options: unknown,
      bundle: Bundle,
    ): void {
      const chunks = Object.values(bundle).filter(
        (output) => output.type === "chunk",
      );
      const first = new Set<string>();
      for (const { fileName, isEntry } of chunks) {
        if (isEntry) {
          addWithImports(bundle, fileName, first);
        }
      }
      // The files of each part, its own first.
      const parts: string[][] = [];
      for (const part of new Set(
        chunks.flatMap((chunk) => chunk.dynamicImports),
      )) {
        const files = [...addWithImports(bundle, part, new Set(first))].slice(
          first.size,
        );
        if (files.length > 1) {
          parts.push(files);
        }
      }
      const listed = parts.map((files) =>
        files.map((file) => `./${posix.basename(file)}`),
      );
      const source = `const PARTS = ${JSON.stringify(listed)};${LOADING}`;
      const digest = createHash("sha256").update(source).digest("base64url");
      // Under `assets/` as they are, where a browser keeps it.
      const loader = `assets/late-parts-${digest.slice(0, 8)}.js`;
      this.emitFile({ type: "asset", fileName: loader, source });
      for (const chunk of chunks) {
        for (const part of chunk.dynamicImports) {
          const place = parts.findIndex(([own]) => own === part);
          if (place === -1) {
            continue;
          }
          const path = specifier(chunk.fileName, part);
          const code = ['"', "'", "`"].reduce(
            (written, quote) =>
              written.replaceAll(
                `import(${quote}${path}${quote})`,
                `import("${specifier(chunk.fileName, loader)}").then(l=>l.load(${String(place)}))`,
              ),
            chunk.code,
          );
          if (code === chunk.code) {
            throw new Error(
              `${chunk.fileName} loads ${part} in a way unknown here`,
            );
          }
          chunk.code = code;
        }
      }
    },
  },
};
