import { FRAME_SCRIPT_HASHES } from "@provatia/player-components/frame-script-hashes";
import { defineConfig } from "vite";

import {
  bundledLicense,
  PLAYER_LICENSES,
} from "../../scripts/bundles/bundled-files.ts";
import { LATE_PARTS } from "../../scripts/bundles/late-parts.ts";
import { RESOLVED_TOKENS } from "../../scripts/bundles/resolved-tokens.ts";

/**
 * The assessment platform the development server sends the API's requests
 * to: `PROVATIA_PLATFORM_URL`, or one served locally as `docs/platform.md`
 * describes. Through it the staff interface and the API share an origin,
 * which the staff session cookie and the refusal of a changing request
 * from another origin require, as they do when the platform serves the
 * build.
 */
const PLATFORM_URL =
  process.env["PROVATIA_PLATFORM_URL"] ?? "http://127.0.0.1:8082";

// Beside the page and its files, the build writes
// `frame-script-hashes.json`, the hash sources of the scripts the frame of
// a portable custom interaction runs inline, which the assessment platform
// adds to the page's content security policy.
export default defineConfig({
  // The manifest lists each chunk with its static and dynamic imports, which
  // scripts/check-bundle-size.ts reads.
  build: {
    manifest: true,
    // The page's content security policy takes a font from a file alone.
    assetsInlineLimit: (path) => (path.endsWith(".woff2") ? false : undefined),
    // The notices of the packages the bundle holds, beside it.
    license: { fileName: "third-party-notices.md" },
  },
  server: { proxy: { "/v1": PLATFORM_URL } },
  plugins: [
    LATE_PARTS,
    RESOLVED_TOKENS,
    PLAYER_LICENSES,
    bundledLicense(
      "katex-fonts-OFL.txt",
      new URL(
        "src/screens/item-bank/question/formula/katex-fonts-OFL.txt",
        import.meta.url,
      ),
    ),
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
});
