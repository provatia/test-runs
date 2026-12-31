/**
 * Builds the script the frame of a portable custom interaction runs inline:
 * RequireJS and, after it, the bootstrap of `frame/bootstrap.ts` compiled into
 * a classic script, minified, since the frame's document carries it in the
 * chunk of the component; and its SHA-256 hash, by which a content security
 * policy allows it. It writes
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

const REQUIRE_JS = createRequire(import.meta.url).resolve(
  "requirejs/require.js",
);
// RequireJS calls `eval` for the text a loader plugin gives, which the policy
// of the frame refuses. A direct call may read each name around it, so that the
// minifier would shorten none.
const requireJs = await transformWithOxc(
  await readFile(REQUIRE_JS, "utf8"),
  REQUIRE_JS,
  { sourceType: "script", define: { eval: "globalThis.eval" } },
);
const bootstrap = await transformWithOxc(
  await readFile(BOOTSTRAP, "utf8"),
  BOOTSTRAP.pathname,
);
const { code, errors } = await minify(
  "frame.js",
  `${requireJs.code}\n${bootstrap.code}`,
  // The licence comment of RequireJS is kept in place.
  { module: false, codegen: { legalComments: "inline" } },
);
if (errors.length > 0) {
  throw new Error(
    `the frame's script cannot be minified: ${errors[0]?.message ?? ""}`,
  );
}
if (/<\/script/i.test(code)) {
  throw new Error("the frame's script holds </script, which ends its element");
}
// The digest of the script's text in UTF-8, in base64 (Content Security Policy
// Level 3, sections 2.3.1 and 6.7.3.3).
const digest = createHash("sha256").update(code, "utf8").digest("base64");
await writeFile(
  BUILT,
  [
    "// Written by scripts/build-frame.ts; not committed.",
    "",
    "/** RequireJS, and the bootstrap of `frame/bootstrap.ts`, minified. */",
    `export const FRAME_SCRIPT = ${JSON.stringify(code)};`,
    "",
    "/** The hash source of `FRAME_SCRIPT`. */",
    `export const FRAME_SCRIPT_HASH = "'sha256-${digest}'";`,
    "",
  ].join("\n"),
);
