/**
 * The licences of what a bundle holds within its scripts or as a file, which
 * Vite, whose `build.license` reads the modules it bundles, does not see.
 */
import { readFileSync } from "node:fs";

/** A plugin of Vite that writes the licence at `source` as `fileName`. */
export function bundledLicense(fileName: string, source: URL) {
  return {
    name: `provatia-bundled-license:${fileName}`,
    generateBundle(this: {
      emitFile: (file: {
        type: "asset";
        fileName: string;
        source: string;
      }) => string;
    }): void {
      this.emitFile({
        type: "asset",
        fileName,
        source: readFileSync(source, "utf8"),
      });
    },
  };
}

/**
 * The licences of what the player holds: the font of formulas, and RequireJS,
 * which the frame of a portable custom interaction runs.
 */
export const PLAYER_LICENSES = [
  bundledLicense(
    "formulas-OFL.txt",
    new URL("../../packages/tokens/assets/formulas-OFL.txt", import.meta.url),
  ),
  bundledLicense(
    "requirejs-MIT.txt",
    new URL(
      "../../packages/player-components/requirejs-MIT.txt",
      import.meta.url,
    ),
  ),
];
