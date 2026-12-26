import { FRAME_SCRIPT_HASHES } from "@provatia/player-components/frame-script-hashes";
import { defineConfig } from "vite";

import {
  bundledFile,
  bundledLicense,
  PLAYER_LICENSES,
} from "../../scripts/bundles/bundled-files.ts";
import { LATE_PARTS } from "../../scripts/bundles/late-parts.ts";
import { RESOLVED_TOKENS } from "../../scripts/bundles/resolved-tokens.ts";

/**
 * The assessment platform the development server sends the API's requests
 * to: `PROVATIA_PLATFORM_URL`, or that of `pnpm serve-local`. Through it the
 * staff interface and the API share an origin, which the staff session cookie
 * and the refusal of a changing request from another origin require, as they
 * do when the platform serves the build.
 */
const PLATFORM_URL =
  process.env["PROVATIA_PLATFORM_URL"] ?? "http://127.0.0.1:8082";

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
  // The address that the README has the platform take changes from. Vite serves
  // `localhost` otherwise, which is ::1 on a Mac.
  server: { host: "127.0.0.1", proxy: { "/v1": PLATFORM_URL } },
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
    // Vite takes the one licence of each package, and those of Temml and
    // MathLive name nobody else whose code they hold.
    bundledLicense(
      "temml-and-mathlive-notices.txt",
      new URL(
        "src/screens/item-bank/question/formula/temml-and-mathlive-notices.txt",
        import.meta.url,
      ),
      new URL("../player/LICENSE", import.meta.url),
    ),
    // The hash sources of the scripts that the frame of a portable custom
    // interaction runs inline, which the assessment platform adds to the
    // page's content security policy.
    bundledFile(
      "frame-script-hashes.json",
      JSON.stringify(FRAME_SCRIPT_HASHES),
    ),
  ],
});
