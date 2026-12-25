/**
 * Builds the scripts the frame of a portable custom interaction runs inline:
 * RequireJS, and the bootstrap of `frame/bootstrap.ts` compiled into a
 * classic script, each minified, since the frame's document carries them in
 * the chunk of the component; and the SHA-256 hash of each, by which a
 * content security policy allows it. It writes
 * `src/interactions/portable-custom/built-frame-scripts.ts`, which is not
 * committed.
 *
 * Usage: `node scripts/build-frame.ts`, before `tsc` compiles `src/`.
 */
import { createHash } from "node:crypto";
import { readFile, writeFile } from "node:fs/promises";
import { createRequire } from "node:module";

import { minify, transformWithOxc } from "vite";

/** The module this script writes. */
const BUILT = new URL(
  "../src/interactions/portable-custom/built-frame-scripts.ts",
  import.meta.url,
);

/** The bootstrap's source. */
const BOOTSTRAP = new URL("../frame/bootstrap.ts", import.meta.url);

/**
 * `code`, the classic script in the file `name`, minified; its licence
 * comment, as RequireJS carries one, is kept in place.
 */
async function minified(name: string, code: string): Promise<string> {
  const { code: result, errors } = await minify(name, code, {
    module: false,
    codegen: { legalComments: "inline" },
  });
  if (errors.length > 0) {
    throw new Error(`${name} cannot be minified: ${errors[0]?.message ?? ""}`);
  }
  return result;
}

/**
 * The source expression of a content security policy that allows the
 * inline script `script` by its SHA-256 hash: the digest of its text in
 * UTF-8, in base64 (Content Security Policy Level 3, sections 2.3.1 and
 * 6.7.3.3).
 */
function hashSource(script: string): string {
  return `'sha256-${createHash("sha256").update(script, "utf8").digest("base64")}'`;
}

/**
 * `script` as the text of an inline `script` element, which ends at the
 * first `</script`.
 */
function inline(name: string, script: string): string {
  if (/<\/script/i.test(script)) {
    throw new Error(`${name} holds </script, which would end its element`);
  }
  return script;
}

const requireJs = await readFile(
  createRequire(import.meta.url).resolve("requirejs/require.js"),
  "utf8",
);
const bootstrap = await transformWithOxc(
  await readFile(BOOTSTRAP, "utf8"),
  BOOTSTRAP.pathname,
);
const scripts = {
  REQUIRE_JS: inline("RequireJS", await minified("require.js", requireJs)),
  BOOTSTRAP: inline(
    "the bootstrap",
    await minified("bootstrap.js", bootstrap.code),
  ),
};
await writeFile(
  BUILT,
  [
    "// Written by scripts/build-frame.ts; not committed.",
    "",
    "/** RequireJS, minified. */",
    `export const REQUIRE_JS = ${JSON.stringify(scripts.REQUIRE_JS)};`,
    "",
    "/** The bootstrap of `frame/bootstrap.ts`, as a minified classic script. */",
    `export const BOOTSTRAP = ${JSON.stringify(scripts.BOOTSTRAP)};`,
    "",
    "/** The hash sources of `REQUIRE_JS` and `BOOTSTRAP`, in that order. */",
    `export const SCRIPT_HASHES = ${JSON.stringify([
      hashSource(scripts.REQUIRE_JS),
      hashSource(scripts.BOOTSTRAP),
    ])} as const;`,
    "",
  ].join("\n"),
);
