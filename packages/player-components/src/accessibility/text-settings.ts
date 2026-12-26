import { childText, numberOf, positiveOf } from "./pnp-document.js";

/** The generic font faces of a PNP document's `font-face`. */
const GENERIC_FONT_FACES = [
  "serif",
  "sans serif",
  "monospaced",
  "cursive",
  "fantasy",
] as const;

/** A generic font face of a PNP document's `font-face`. */
export type GenericFontFace = (typeof GENERIC_FONT_FACES)[number];

/** The default of `font-size`, in points, the size the theme shows. */
export const DEFAULT_FONT_SIZE = 12;

/**
 * The least `font-size` that is in points: one below it is a multiple of the
 * default (interpretation INT-103 of the conformance suite).
 */
const LEAST_POINTS = 6;

/**
 * The fonts and the spacing of a PNP document's `text-appearance`, each where
 * the document gives it.
 */
export interface TextSettings {
  /** How many times as large as the theme shows it the text is. */
  readonly scale: number;
  /** The fonts of `font-face`, by name, in the document's order. */
  readonly fontNames: readonly string[];
  readonly genericFontFace: GenericFontFace | undefined;
  /**
   * How many times as far apart as in the theme the lines are: `line-height`,
   * or else `line-spacing` (interpretation INT-076).
   */
  readonly lineHeight: number | undefined;
  /** In points, as the space between words is. */
  readonly letterSpacing: number | undefined;
  readonly wordSpacing: number | undefined;
  readonly uniformFontSizing: boolean;
}

/** How many times as large as the theme's a `font-size` of `size` is. */
function scaleOf(size: number): number {
  return size < LEAST_POINTS ? size : size / DEFAULT_FONT_SIZE;
}

/** The settings of `appearance`, a `text-appearance` element. */
export function textSettings(appearance: Element): TextSettings {
  const face = [...appearance.children].find(
    (child) => child.localName === "font-face",
  );
  const generic =
    face === undefined ? undefined : childText(face, "generic-font-face");
  return {
    scale: scaleOf(
      positiveOf(childText(appearance, "font-size")) ?? DEFAULT_FONT_SIZE,
    ),
    fontNames: [...(face?.children ?? [])]
      .filter((font) => font.localName === "font-name")
      .map((font) => font.textContent.replaceAll(/\s+/g, " ").trim()),
    genericFontFace: GENERIC_FONT_FACES.find((known) => known === generic),
    lineHeight:
      positiveOf(childText(appearance, "line-height")) ??
      positiveOf(childText(appearance, "line-spacing")),
    letterSpacing: numberOf(childText(appearance, "letter-spacing")),
    wordSpacing: numberOf(childText(appearance, "word-spacing")),
    uniformFontSizing: [...appearance.children].some(
      (child) => child.localName === "uniform-font-sizing",
    ),
  };
}
