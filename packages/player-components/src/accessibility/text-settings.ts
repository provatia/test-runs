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

/**
 * The fonts and the spacing of a PNP document's `text-appearance`, each where
 * the document gives it: sizes and spacings in points, and the height of a
 * line as a multiple of the font size, from `line-height` or else
 * `line-spacing`, as interpretation INT-076 of the conformance suite reads
 * them.
 */
export interface TextSettings {
  readonly fontSize: number | undefined;
  /** The fonts of `font-face`, by name, in the document's order. */
  readonly fontNames: readonly string[];
  readonly genericFontFace: GenericFontFace | undefined;
  readonly lineHeight: number | undefined;
  readonly letterSpacing: number | undefined;
  readonly wordSpacing: number | undefined;
  readonly uniformFontSizing: boolean;
}

/** The settings of `appearance`, a `text-appearance` element. */
export function textSettings(appearance: Element): TextSettings {
  const face = [...appearance.children].find(
    (child) => child.localName === "font-face",
  );
  const generic =
    face === undefined ? undefined : childText(face, "generic-font-face");
  return {
    fontSize: positiveOf(childText(appearance, "font-size")),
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
