import { FRAME_SCRIPT_HASHES } from "@provatia/player-components/frame-script-hashes";
import { STYLESHEET } from "@provatia/tokens";
import { defineConfig } from "vite";

import { COMPACT_TEMPLATES } from "../../scripts/bundles/compact-templates.ts";
import { PLAYER_LICENSES } from "../../scripts/bundles/bundled-files.ts";
import { LATE_PARTS } from "../../scripts/bundles/late-parts.ts";

/**
 * The modules of the chunk `player`, beside which the entry module only
 * names what it exports: the entry's, with every module it imports
 * statically, and those that most interactions share, with theirs, so that
 * the code of an interaction as common as the choice interaction is one
 * file, which names no other for the browser to ask for next.
 */
const INITIAL_MODULES =
  /\/player\/src\/index\.ts$|\/player-components\/dist\/(?:content\/response-values|interactions\/(?:activation|choice-selection|interaction-element|label-styles|vertical-writing-styles|vocabulary))\.js$|\/lit(?:-html)?\/directives\/ref\.js$/;

// The bundle a page loads with one script element, as the LTI tool's
// player page does: the entry module, which names what the bundle exports,
// the chunk `player` with the code every attempt runs, and each interaction
// component in a chunk of its own that loads when an item first uses it.
// Beside them is `tokens.css`, the stylesheet of the
// tokens, for a page that shows the components' tokens without the player,
// as the LTI tool's deep linking picker does; and
// `frame-script-hashes.json`, the hash sources of the scripts the frame of a
// portable custom interaction runs inline, a JSON array of strings, which
// the LTI tool adds to its player page's content security policy.
export default defineConfig({
  build: {
    outDir: "dist/bundle",
    emptyOutDir: true,
    // Lists each chunk with its static and dynamic imports, which
    // scripts/check-bundle-size.ts at the repository's root reads.
    manifest: true,
    // The notices of the packages the bundle holds, beside it.
    license: { fileName: "third-party-notices.md" },
    lib: {
      entry: "src/index.ts",
      formats: ["es"],
      fileName: "provatia-player",
    },
    rolldownOptions: {
      output: {
        // Under `assets/`, where a server lets a browser keep them, since
        // their names change with their content.
        chunkFileNames: "assets/[name]-[hash].js",
        codeSplitting: {
          groups: [{ name: "player", test: INITIAL_MODULES }],
        },
        // By default Vite keeps the whitespace of a library's ES modules,
        // whose removal takes the annotations of pure calls with it, by
        // which the build of a page leaves unused code out (Vite, "Build
        // Options", `build.minify`). A page loads this bundle as it is.
        minify: true,
      },
    },
  },
  plugins: [
    LATE_PARTS,
    COMPACT_TEMPLATES,
    PLAYER_LICENSES,
    {
      name: "provatia-tokens-stylesheet",
      generateBundle() {
        this.emitFile({
          type: "asset",
          fileName: "tokens.css",
          source: STYLESHEET,
        });
        this.emitFile({
          type: "asset",
          fileName: "frame-script-hashes.json",
          source: JSON.stringify(FRAME_SCRIPT_HASHES),
        });
      },
    },
  ],
});
