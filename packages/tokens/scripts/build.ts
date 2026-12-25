/**
 * Builds the stylesheet of the token files under `tokens/`, in the Design
 * Tokens Community Group format, with Style Dictionary, and the stylesheets
 * of the parts under `src/parts/`. It writes `dist/tokens.css` with its type
 * declaration; `src/built-stylesheet.ts`, whose stylesheet `src/index.ts`
 * exports as `STYLESHEET`; and a module `dist/parts/<part>.js` for each part, which
 * exports its rules as a `CSSStyleSheet` for a shadow root to adopt; and
 * `src/built-formula-font.ts`, which holds the font of formulas. None of them
 * is committed.
 *
 * The root element carries every token with the light variant's colours.
 * The dark and high-contrast variants replace the colours when the
 * candidate's system prefers them, and on an element whose
 * `data-provatia-variant` attribute names them; reduced motion makes every
 * duration zero. A token that refers to another is written as a reference
 * to the other's custom property, so a host that overrides a token changes
 * every token built on it.
 *
 * A custom property whose value refers to another is resolved on the
 * element that declares it, and its descendants inherit the result. A
 * component token therefore refers to no other: it would keep the root's
 * colour inside an element that names another variant.
 *
 * Each rule of a variant also sets `color-scheme`, `dark` for the dark
 * variant and `light` for the others, which the browser draws its own
 * controls in.
 *
 * Usage: `node scripts/build.ts`, before `tsc` compiles `src/`.
 */
import { mkdir, readdir, readFile, writeFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import StyleDictionary from "style-dictionary";
import type { TransformedToken } from "style-dictionary/types";
import { formattedVariables } from "style-dictionary/utils";

import { type Variant, VARIANTS } from "../src/variants.ts";

/** The token directory of the package. */
export const TOKEN_DIRECTORY = new URL("../tokens/", import.meta.url);

/** The directory of the stylesheets of the parts. */
const PART_DIRECTORY = new URL("../src/parts/", import.meta.url);

/** The token files whose values no variant changes. */
const SHARED_FILES = [
  "primitive.tokens.json",
  "semantic.tokens.json",
  "component.tokens.json",
];

/** The first line of each stylesheet. */
const GENERATED =
  "/* Generated from tokens/ by scripts/build.ts. Do not edit. */\n";

/** The declaration of the colour scheme the browser draws its controls in for `variant`. */
function colorScheme(variant: Variant): string {
  return `  color-scheme: ${variant === "dark" ? "dark" : "light"};`;
}

/** The file that holds a variant's colours. */
function variantFile(variant: Variant): string {
  return `variants/${variant}.tokens.json`;
}

/**
 * The tokens of `files` in `directory`, transformed for CSS, with the
 * dictionary they belong to, which also holds the tokens of `context` that
 * they may refer to.
 */
async function loadTokens(
  directory: URL,
  files: readonly string[],
  context: readonly string[],
) {
  const path = (file: string) => fileURLToPath(new URL(file, directory));
  const dictionary = await new StyleDictionary({
    source: [...context, ...files].map(path),
    usesDtcg: true,
    log: { verbosity: "silent" },
    platforms: { css: { transformGroup: "css", prefix: "provatia" } },
  }).getPlatformTokens("css");
  const included = new Set(files.map(path));
  return {
    dictionary,
    tokens: dictionary.allTokens.filter((token) =>
      included.has(token.filePath),
    ),
  };
}

/**
 * The custom property declarations of the tokens of `files`, one per line;
 * a reference to another token is written as a reference to its custom
 * property. A token's description stays in its token file, so that the
 * stylesheet a page loads carries no comments.
 */
async function customProperties(
  directory: URL,
  files: readonly string[],
  context: readonly string[] = [],
): Promise<string> {
  const { dictionary, tokens } = await loadTokens(directory, files, context);
  return formattedVariables({
    format: "css",
    dictionary: { ...dictionary, allTokens: tokens },
    outputReferences: true,
    usesDtcg: true,
    formatting: { commentStyle: "none" },
  });
}

/** `body` in a rule for `selector`, optionally inside the at-rule `media`. */
function cssRule(selector: string, body: string, media?: string): string {
  const block = `${selector} {\n${body}\n}\n`;
  return media === undefined
    ? block
    : `@media ${media} {\n${block.replace(/^(?=.)/gm, "  ")}}\n`;
}

/** The CSS of the tokens in `directory`. */
export async function buildCss(
  directory: URL = TOKEN_DIRECTORY,
): Promise<string> {
  const colors = async (variant: Variant) =>
    `${colorScheme(variant)}\n${await customProperties(
      directory,
      [variantFile(variant)],
      ["primitive.tokens.json"],
    )}`;
  const reducedMotion = await customProperties(
    directory,
    ["reduced-motion.tokens.json"],
    ["primitive.tokens.json"],
  );
  return [
    GENERATED,
    cssRule(
      ":root",
      `${colorScheme("light")}\n${await customProperties(directory, [
        ...SHARED_FILES,
        variantFile("light"),
      ])}`,
    ),
    cssRule(":root", await colors("dark"), "(prefers-color-scheme: dark)"),
    cssRule(":root", await colors("high-contrast"), "(prefers-contrast: more)"),
    ...(await Promise.all(
      VARIANTS.map(async (variant) =>
        cssRule(`[data-provatia-variant="${variant}"]`, await colors(variant)),
      ),
    )),
    cssRule(":root", reducedMotion, "(prefers-reduced-motion: reduce)"),
  ].join("\n");
}

/**
 * The tokens of `variant`, transformed for CSS and with references
 * resolved, by custom property name.
 */
export async function resolvedTokens(
  variant: Variant,
  directory: URL = TOKEN_DIRECTORY,
): Promise<Map<string, TransformedToken>> {
  const { tokens } = await loadTokens(
    directory,
    [...SHARED_FILES, variantFile(variant)],
    [],
  );
  return new Map(tokens.map((token) => [`--${token.name}`, token]));
}

/**
 * The rules of the stylesheet `css`, without its comments and its layout,
 * which a script that carries them has no use for.
 */
export function compact(css: string): string {
  return css
    .replace(/\/\*[\s\S]*?\*\//g, "")
    .replace(/\s+/g, " ")
    .trim();
}

/**
 * The module of the part `name`, whose stylesheet is `css`: it exports the
 * rules as a constant named for the part.
 */
function partModule(name: string, css: string): string {
  const constant = name.toUpperCase();
  return `// Generated from src/parts/${name}.css by scripts/build.ts. Do not edit.
export const ${constant} = new CSSStyleSheet();
${constant}.replaceSync(${JSON.stringify(compact(css))});
`;
}

if (import.meta.main) {
  const css = await buildCss();
  const output = new URL("../dist/", import.meta.url);
  await mkdir(new URL("parts/", output), { recursive: true });
  await writeFile(new URL("tokens.css", output), css);
  // TypeScript checks that a side-effect import resolves, and a stylesheet
  // has no declarations of its own.
  await writeFile(
    new URL("tokens.css.d.ts", output),
    "// Generated by scripts/build.ts. Do not edit.\nexport {};\n",
  );
  for (const file of await readdir(PART_DIRECTORY)) {
    const name = file.replace(/\.css$/, "");
    const rules = await readFile(new URL(file, PART_DIRECTORY), "utf8");
    await writeFile(
      new URL(`parts/${name}.js`, output),
      partModule(name, rules),
    );
    await writeFile(
      new URL(`parts/${name}.d.ts`, output),
      `// Generated by scripts/build.ts. Do not edit.\nexport declare const ${name.toUpperCase()}: CSSStyleSheet;\n`,
    );
  }
  await writeFile(
    new URL("../src/built-stylesheet.ts", import.meta.url),
    `// Generated from tokens/ by scripts/build.ts. Do not edit.\nexport const BUILT_STYLESHEET = ${JSON.stringify(compact(css))};\n`,
  );
  const font = await readFile(
    new URL("../assets/formulas.woff2", import.meta.url),
    "base64",
  );
  await writeFile(
    new URL("../src/built-formula-font.ts", import.meta.url),
    `// Generated from assets/formulas.woff2 by scripts/build.ts. Do not edit.\nexport const FORMULA_FONT = "${font}";\n`,
  );
}
