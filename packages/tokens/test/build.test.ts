import {
  cp,
  mkdtemp,
  readdir,
  readFile,
  rm,
  writeFile,
} from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { expect, test } from "vitest";

import {
  buildCss,
  compact,
  resolvedTokens,
  TOKEN_DIRECTORY,
} from "../scripts/build.ts";
import {
  SEMANTIC_TOKENS,
  STYLESHEET,
  type Variant,
  VARIANTS,
} from "../src/index.ts";

/**
 * The colour pairs the components put next to each other: text, or the
 * boundary of a control, a focus indicator, or a state.
 */
const PAIRS: [string, string, "text" | "boundary"][] = [
  ["text-default", "surface-default", "text"],
  ["text-default", "surface-sunken", "text"],
  ["text-muted", "surface-default", "text"],
  ["text-muted", "surface-sunken", "text"],
  ["text-default", "selected-surface", "text"],
  ["text-muted", "selected-surface", "text"],
  ["text-on-action", "action-default", "text"],
  ["text-on-action", "action-hover", "text"],
  ["text-on-highlight", "highlight", "text"],
  ["action-default", "surface-default", "boundary"],
  ["action-default", "surface-sunken", "boundary"],
  ["status-error", "surface-default", "text"],
  ["status-error", "surface-sunken", "text"],
  ["border-default", "surface-default", "boundary"],
  ["border-default", "surface-sunken", "boundary"],
  ["focus", "surface-default", "boundary"],
  ["focus", "surface-sunken", "boundary"],
  ["focus", "selected-surface", "boundary"],
  ["selected-border", "selected-surface", "boundary"],
  ["selected-border", "surface-default", "boundary"],
  ["selected-border", "surface-sunken", "boundary"],
];

/**
 * The least contrast of each kind of pair in each variant, from WCAG 2.2:
 * 4.5 for text (1.4.3 Contrast (Minimum)), and 7 in the high-contrast
 * variant (1.4.6 Contrast (Enhanced)); 3 for a boundary (1.4.11 Non-text
 * Contrast).
 */
const MIN_CONTRAST: Record<Variant, Record<"text" | "boundary", number>> = {
  light: { text: 4.5, boundary: 3 },
  dark: { text: 4.5, boundary: 3 },
  "high-contrast": { text: 7, boundary: 3 },
};

/** The tiers of the tokens, each the first group of a token's path. */
const TIERS = ["primitive", "semantic", "component"];

/**
 * The token types of the Design Tokens Format Module 2025.10, sections 8
 * and 9.
 */
const TOKEN_TYPES = new Set([
  "color",
  "dimension",
  "fontFamily",
  "fontWeight",
  "duration",
  "cubicBezier",
  "number",
  "strokeStyle",
  "border",
  "transition",
  "shadow",
  "gradient",
  "typography",
]);

/** A token of a token file, with the type it has or inherits. */
interface PublishedToken {
  readonly path: readonly string[];
  readonly type: unknown;
}

/**
 * The tokens of the group `group` at `path`: the objects with a `$value`
 * (section 5.1 of the Design Tokens Format Module 2025.10), each with its
 * `$type` or that of its closest group with one (section 5.2.2).
 */
function publishedTokens(
  group: Record<string, unknown>,
  path: readonly string[],
  inheritedType: unknown,
): PublishedToken[] {
  const type = group["$type"] ?? inheritedType;
  if ("$value" in group) {
    return [{ path, type }];
  }
  return Object.entries(group)
    .filter(([name]) => !name.startsWith("$"))
    .flatMap(([name, member]) =>
      publishedTokens(member as Record<string, unknown>, [...path, name], type),
    );
}

/** The value of the custom property `name` in the rule for `selector`. */
function declared(css: string, selector: string, name: string): string {
  const start = css.indexOf(`${selector} {`);
  const rule = css.slice(start, css.indexOf("}", start));
  return new RegExp(`${name}: ([^;]+);`).exec(rule)?.[1] ?? "";
}

/** The relative luminance of an sRGB colour, as WCAG 2.2 defines it. */
function luminance(hex: string): number {
  const [red, green, blue] = [1, 3, 5].map((start) => {
    const channel = parseInt(hex.slice(start, start + 2), 16) / 255;
    return channel <= 0.04045
      ? channel / 12.92
      : ((channel + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * (red ?? 0) + 0.7152 * (green ?? 0) + 0.0722 * (blue ?? 0);
}

/**
 * `hex`, an sRGB colour, beneath the line reader's bands: multiplied by
 * the colour of `multiplied` and then screened by that of `screened`, as
 * the compositing of `mix-blend-mode` defines `multiply` and `screen`
 * (Compositing and Blending Level 1, sections 10.1.2 and 10.1.3).
 */
function beneathBands(
  hex: string,
  multiplied: string,
  screened: string,
): string {
  const channels = (color: string) =>
    [1, 3, 5].map((start) => parseInt(color.slice(start, start + 2), 16) / 255);
  const [band, glow] = [channels(multiplied), channels(screened)];
  return `#${channels(hex)
    .map((channel, index) => {
      const product = channel * (band[index] ?? 1);
      const shown = product + (glow[index] ?? 0) - product * (glow[index] ?? 0);
      return Math.round(shown * 255)
        .toString(16)
        .padStart(2, "0");
    })
    .join("")}`;
}

/** The contrast ratio of two colours, as WCAG 2.2 defines it. */
function contrast(first: string, second: string): number {
  const [lighter, darker] = [luminance(first), luminance(second)].sort(
    (a, b) => b - a,
  );
  return ((lighter ?? 0) + 0.05) / ((darker ?? 0) + 0.05);
}

test("the build gives every tier its custom properties, with references kept", async () => {
  const css = await buildCss();
  expect(declared(css, ":root", "--provatia-primitive-color-blue-600")).toBe(
    "#2f6bed",
  );
  expect(declared(css, ":root", "--provatia-semantic-color-focus")).toBe(
    "var(--provatia-primitive-color-blue-600)",
  );
  expect(declared(css, ":root", "--provatia-component-check-size")).toBe(
    "24px",
  );
  expect(
    declared(
      css,
      '[data-provatia-variant="dark"]',
      "--provatia-semantic-color-focus",
    ),
  ).toBe("var(--provatia-primitive-color-blue-300)");
});

test("no component token refers to another token, so an element that names a variant takes every colour of it", async () => {
  const declarations = [
    ...(await buildCss()).matchAll(/--provatia-component-[^:]+: ([^;]+);/g),
  ].map(([, value]) => value);
  expect(declarations.length).toBeGreaterThan(0);
  expect(declarations.filter((value) => value?.includes("var("))).toEqual([]);
});

test("each variant's rules set the colour scheme the browser draws its controls in", async () => {
  const css = await buildCss();
  expect(declared(css, ":root", "color-scheme")).toBe("light");
  expect(declared(css, '[data-provatia-variant="dark"]', "color-scheme")).toBe(
    "dark",
  );
  expect(
    declared(css, '[data-provatia-variant="high-contrast"]', "color-scheme"),
  ).toBe("light");
});

test("a changed token value changes the custom properties", async () => {
  const directory = await mkdtemp(join(tmpdir(), "provatia-tokens-"));
  try {
    await cp(TOKEN_DIRECTORY, directory, { recursive: true });
    const file = join(directory, "primitive.tokens.json");
    const tokens = JSON.parse(await readFile(file, "utf8")) as {
      primitive: { color: { blue: Record<string, { $value: unknown }> } };
    };
    tokens.primitive.color.blue["600"] = {
      $value: {
        colorSpace: "srgb",
        components: [0x2a / 255, 0x5d / 255, 0xb0 / 255],
        hex: "#2a5db0",
      },
    };
    await writeFile(file, JSON.stringify(tokens));
    const css = await buildCss(pathToFileURL(`${directory}/`));
    expect(declared(css, ":root", "--provatia-primitive-color-blue-600")).toBe(
      "#2a5db0",
    );
    expect(css).not.toContain("#2f6bed");
  } finally {
    await rm(directory, { recursive: true });
  }
});

/** player/design-system#Published format */
test("each token of the token files has a value and a type of the format, and belongs to a tier", async () => {
  const files = (await readdir(TOKEN_DIRECTORY, { recursive: true })).filter(
    (file) => file.endsWith(".tokens.json"),
  );
  expect(files.length).toBeGreaterThan(0);
  for (const file of files) {
    const tokens = publishedTokens(
      JSON.parse(
        await readFile(new URL(file, TOKEN_DIRECTORY), "utf8"),
      ) as Record<string, unknown>,
      [],
      undefined,
    );
    expect(tokens.length, file).toBeGreaterThan(0);
    for (const { path, type } of tokens) {
      const name = `${file}: ${path.join(".")}`;
      expect(TIERS, name).toContain(path[0]);
      expect(TOKEN_TYPES, name).toContain(type);
    }
  }
});

/** player/design-system#Variants */
test("each token has a value in the light, dark, and high-contrast variants", async () => {
  const names = await Promise.all(
    VARIANTS.map(async (variant) => [
      ...(await resolvedTokens(variant)).keys(),
    ]),
  );
  const [light, ...others] = names;
  for (const other of others) {
    expect(new Set(other)).toEqual(new Set(light));
  }
});

test.each(VARIANTS)(
  "the colours of the %s variant meet the contrast WCAG 2.2 requires",
  async (variant: Variant) => {
    const tokens = await resolvedTokens(variant);
    const color = (name: string) =>
      String(tokens.get(`--provatia-semantic-color-${name}`)?.$value);
    for (const [foreground, background, kind] of PAIRS) {
      expect(
        contrast(color(foreground), color(background)),
        `${foreground} on ${background}`,
      ).toBeGreaterThanOrEqual(MIN_CONTRAST[variant][kind]);
    }
  },
);

test.each(VARIANTS)(
  "beneath the line reader's bands, the colours of the %s variant keep the contrast WCAG 2.2 requires",
  async (variant: Variant) => {
    const tokens = await resolvedTokens(variant);
    const color = (name: string) =>
      String(tokens.get(`--provatia-semantic-color-${name}`)?.$value);
    const beneath = (name: string) =>
      beneathBands(
        color(name),
        color("line-reader"),
        color("line-reader-screen"),
      );
    for (const [foreground, background, kind] of PAIRS) {
      expect(
        contrast(beneath(foreground), beneath(background)),
        `${foreground} on ${background} beneath the bands`,
      ).toBeGreaterThanOrEqual(MIN_CONTRAST[variant][kind]);
    }
  },
);

test("the package exports the stylesheet the token files build", async () => {
  expect(STYLESHEET).toBe(compact(await buildCss()));
});

test("the package exports the name of each semantic token the stylesheet declares, once", () => {
  const declared = new Set(
    [...STYLESHEET.matchAll(/(--provatia-[a-z0-9-]+):/g)].map(
      ([, name]) => name,
    ),
  );
  expect(new Set(SEMANTIC_TOKENS).size).toBe(SEMANTIC_TOKENS.length);
  expect(SEMANTIC_TOKENS).toEqual(
    [...declared].filter((name) => name?.startsWith("--provatia-semantic-")),
  );
});
