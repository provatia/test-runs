import { readFileSync } from "node:fs";

import { FRAME_SCRIPT_HASHES } from "@provatia/player-components/frame-script-hashes";
import { defineConfig, type Plugin } from "vite";

import { COMPACT_TEMPLATES } from "../../scripts/bundles/compact-templates.ts";
import { PLAYER_LICENSES } from "../../scripts/bundles/bundled-files.ts";
import { LATE_PARTS } from "../../scripts/bundles/late-parts.ts";
import { RESOLVED_TOKENS } from "../../scripts/bundles/resolved-tokens.ts";

/**
 * The assessment platform the development server sends the candidate
 * endpoints' requests to: `PROVATIA_PLATFORM_URL`, or that of
 * `pnpm serve-local`.
 */
const PLATFORM_URL =
  process.env["PROVATIA_PLATFORM_URL"] ?? "http://127.0.0.1:8082";

/**
 * Only calls what loads a part, in the place of Vite's own code around it,
 * which is 570 bytes more of the first load, for the stylesheets of a part,
 * of which none here has one.
 */
const NO_LATE_STYLESHEETS: Plugin = {
  name: "provatia-no-late-stylesheets",
  enforce: "pre",
  load: {
    filter: { id: /vite\/preload-helper\.js$/ },
    handler: () => "export const __vitePreload = (load) => load();",
  },
};

/**
 * Puts what `unopened.html` says into the element of each page, which covers it
 * once it has something to show: a browser too old for the script, or without
 * the words of the page, would show an empty one.
 */
const UNOPENED: Plugin = {
  name: "provatia-unopened",
  transformIndexHtml: (page) =>
    page.replace(
      /<provatia-[a-z-]+>/,
      (element) =>
        element +
        readFileSync(new URL("unopened.html", import.meta.url), "utf8"),
    ),
};

/**
 * The candidate pages, and, by `vite build --mode board` and `--mode report`
 * after them, the page of the score board and the lookup page of score
 * reports, each built apart into the same directory: one build of all would
 * hold the code they share in a chunk of its own, which each page would load
 * as a second file, 600 bytes more compressed than one. The assessment
 * platform serves them under `/candidate/`, and the lookup page at each path
 * under `/reports/` too, from which they load their files.
 */
export default defineConfig(({ mode }) =>
  mode === "board" || mode === "report"
    ? {
        base: "/candidate/",
        build: {
          emptyOutDir: false,
          // Beside the manifest of the candidate pages, which
          // scripts/check-bundle-size.ts reads with it.
          manifest: `.vite/${mode}-manifest.json`,
          // Its packages are among those of the candidate pages, whose
          // notices the first build wrote.
          license: false,
          rolldownOptions: { input: `${mode}.html` },
        },
        plugins: [
          LATE_PARTS,
          NO_LATE_STYLESHEETS,
          UNOPENED,
          COMPACT_TEMPLATES,
          RESOLVED_TOKENS,
        ],
      }
    : {
        base: "/candidate/",
        // The manifest lists each chunk with its static and dynamic imports,
        // which scripts/check-bundle-size.ts reads.
        build: {
          manifest: true,
          // The notices of the packages the bundle holds, beside it.
          license: { fileName: "third-party-notices.md" },
        },
        server: { proxy: { "/v1": PLATFORM_URL } },
        plugins: [
          LATE_PARTS,
          NO_LATE_STYLESHEETS,
          UNOPENED,
          COMPACT_TEMPLATES,
          RESOLVED_TOKENS,
          PLAYER_LICENSES,
          // Beside the pages and their files, `frame-script-hashes.json`, the
          // hash sources of the scripts the frame of a portable custom
          // interaction runs inline, which the assessment platform adds to
          // the page's content security policy.
          {
            name: "provatia-frame-script-hashes",
            generateBundle() {
              this.emitFile({
                type: "asset",
                fileName: "frame-script-hashes.json",
                source: JSON.stringify(FRAME_SCRIPT_HASHES),
              });
            },
          },
        ],
      },
);
