/**
 * The files a build writes beside its scripts, such as the licences of what
 * they hold, which Vite, whose `build.license` reads the modules it bundles,
 * does not see.
 */
import { readFileSync } from "node:fs";

/** A plugin of Vite that writes `text` as `fileName`. */
export function bundledFile(fileName: string, text: string) {
  return {
    name: `provatia-bundled-file:${fileName}`,
    generateBundle(this: {
      emitFile: (file: {
        type: "asset";
        fileName: string;
        source: string;
      }) => string;
    }): void {
      this.emitFile({ type: "asset", fileName, source: text });
    },
  };
}

/** A plugin of Vite that writes the licences at `sources` as `fileName`. */
export function bundledLicense(fileName: string, ...sources: readonly URL[]) {
  const texts = sources.map((source) => readFileSync(source, "utf8"));
  return bundledFile(fileName, texts.join(""));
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
