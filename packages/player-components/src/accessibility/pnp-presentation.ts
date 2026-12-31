/**
 * The presentation a candidate's PNP document asks for, as the stylesheets
 * the item renderer adopts. Its values are those the document states, as
 * the shared CSS classes of QTI 3 hold the values their document states,
 * so `scripts/check-component-styles.ts` does not read this module: the
 * zoom amounts, the colours, the fonts, and the sizes and spacings the
 * candidate's document gives, over the design tokens of the theme.
 */
import { sheetOf } from "../content/content-styles.js";
import { type ActiveSupports, elementOf } from "./active-supports.js";
import { positiveOf } from "./pnp-document.js";
import { colorOf, supportColors } from "./support-colors.js";
import {
  type GenericFontFace,
  type TextSettings,
  textSettings,
} from "./text-settings.js";

// What names the theme's variant loads with the rest of the presentation.
export { supportedVariant, VariantOverride } from "./theme-variant.js";

/** The primitive token of the size of running text. */
const BODY_FONT_SIZE = "--provatia-primitive-font-size-16";

/**
 * The semantic font sizes, each with the primitive token it refers to. A
 * scaled size refers to the primitive, as a custom property that refers to
 * itself is invalid, and so a host that declares the presentation inside
 * another's, as the item renderer does the modal feedback, gives the same
 * size.
 */
const FONT_SIZES: readonly (readonly [string, string])[] = [
  ["--provatia-semantic-font-size-body", BODY_FONT_SIZE],
  ["--provatia-semantic-font-size-small", "--provatia-primitive-font-size-14"],
  [
    "--provatia-semantic-font-size-question",
    "--provatia-primitive-font-size-24",
  ],
  [
    "--provatia-semantic-font-size-heading",
    "--provatia-primitive-font-size-28",
  ],
];

/** The semantic line heights, each with the primitive token it refers to. */
const LINE_HEIGHTS: readonly (readonly [string, string])[] = [
  [
    "--provatia-semantic-font-line-height-body",
    "--provatia-primitive-font-line-height-normal",
  ],
  [
    "--provatia-semantic-font-line-height-question",
    "--provatia-primitive-font-line-height-snug",
  ],
  [
    "--provatia-semantic-font-line-height-heading",
    "--provatia-primitive-font-line-height-tight",
  ],
  [
    "--provatia-semantic-font-line-height-arabic",
    "--provatia-primitive-font-line-height-loose",
  ],
];

/** The generic family of CSS each generic font face of PNP names. */
const GENERIC_FAMILIES: Readonly<Record<GenericFontFace, string>> = {
  serif: "serif",
  "sans serif": "sans-serif",
  monospaced: "monospace",
  cursive: "cursive",
  fantasy: "fantasy",
};

/**
 * The rules the item renderer adopts for the supports turned on: those of
 * its own root, where its host and its layout are, which the modal
 * feedback's root adopts too, and those of every root that holds content,
 * its own included.
 */
export interface PnpPresentation {
  readonly own: CSSStyleSheet;
  readonly content: CSSStyleSheet;
}

/** `text` as a string of CSS, quoted, with its quotes and backslashes escaped. */
function cssString(text: string): string {
  return `"${text.replaceAll(/["\\]/g, (character) => `\\${character}`)}"`;
}

/**
 * The colours of the text and of what is drawn in ink with it, each a
 * semantic token that takes the colour the candidate's document gives the
 * foreground.
 */
const FOREGROUND_COLORS = [
  "text-default",
  "text-muted",
  "action-default",
  "action-hover",
  "border-default",
  "selected-border",
];

/** The semantic colours that take the background the document gives. */
const BACKGROUND_COLORS = [
  "surface-default",
  "surface-sunken",
  "selected-surface",
  "text-on-action",
];

/**
 * The declarations that give the theme's semantic tokens the colours
 * `supports` ask for.
 */
function colorDeclarations(supports: ActiveSupports): string[] {
  const { foreground, background } = supportColors(supports);
  // Important, so that they stand over those of the variant named on the host,
  // which the page's stylesheet gives it from outside its shadow root.
  const declare = (names: readonly string[], color: string | undefined) =>
    color === undefined
      ? []
      : names.map(
          (name) => `--provatia-semantic-color-${name}: ${color} !important;`,
        );
  return [
    ...declare(FOREGROUND_COLORS, foreground),
    ...declare(BACKGROUND_COLORS, background),
  ];
}

/**
 * The declarations of the item renderer's host that `appearance` and the
 * magnification of text by `textZoom` ask for: the font, its sizes, and the
 * spacing of letters, words, and lines, the font and its sizes given to the
 * theme's semantic tokens.
 */
function appearanceDeclarations(
  appearance: TextSettings | undefined,
  textZoom: number,
): string[] {
  const scale = (appearance?.scale ?? 1) * textZoom;
  const families = [
    ...(appearance?.fontNames ?? []).map(cssString),
    ...(appearance?.genericFontFace === undefined
      ? []
      : [GENERIC_FAMILIES[appearance.genericFontFace]]),
  ];
  const isUniform = appearance?.uniformFontSizing === true;
  const declarations =
    scale === 1 && !isUniform
      ? []
      : FONT_SIZES.map(
          ([semantic, primitive]) =>
            `${semantic}: calc(${String(scale)} * var(${isUniform ? BODY_FONT_SIZE : primitive}));`,
        );
  if (families.length > 0) {
    declarations.push(
      `--provatia-semantic-font-family-body: ${families.join(", ")};`,
    );
  }
  if (appearance?.letterSpacing !== undefined) {
    declarations.push(`letter-spacing: ${String(appearance.letterSpacing)}pt;`);
  }
  if (appearance?.wordSpacing !== undefined) {
    declarations.push(`word-spacing: ${String(appearance.wordSpacing)}pt;`);
  }
  const lineHeight = appearance?.lineHeight;
  if (lineHeight !== undefined) {
    declarations.push(
      ...LINE_HEIGHTS.map(
        ([semantic, primitive]) =>
          `${semantic}: calc(${String(lineHeight)} * var(${primitive}));`,
      ),
    );
  }
  return declarations;
}

/**
 * How many times its size `magnification` shows the content of the kind
 * `content` that `supports` ask for, where the document says: all of it, its
 * text, or what is no text.
 */
export function zoomOf(
  supports: ActiveSupports,
  content: "all-content" | "text" | "non-text",
): number | undefined {
  return positiveOf(
    [...(elementOf(supports, "magnification")?.children ?? [])]
      .find((child) => child.localName === content)
      ?.getAttribute("zoom-amount"),
  );
}

/**
 * The rules of a root around the item renderer, such as the complete
 * player's, that give it the colours `supports` ask for, so that the item is
 * no island in another colour.
 */
export function surroundingColors(supports: ActiveSupports): CSSStyleSheet {
  return sheetOf(`:host { ${colorDeclarations(supports).join(" ")} }`);
}

/**
 * The rules that show text in each of `sizes`, multiples of the theme's, by
 * `data-size`, drawn smaller where the greatest would fill the panel that
 * offers them; and in each of `colors`, by `data-colors`.
 */
export function sampleStyles(
  sizes: readonly number[],
  colors: ReadonlyMap<
    string,
    { readonly text: string; readonly background: string }
  >,
): CSSStyleSheet {
  const scale = Math.min(1, 3 / Math.max(...sizes, 1));
  return sheetOf(
    [
      ...sizes.map(
        (size) =>
          `[data-size="${String(size)}"] { font-size: calc(${String(size * scale)} * var(${BODY_FONT_SIZE})); }`,
      ),
      ...[...colors].map(
        ([name, { text, background }]) =>
          `[data-colors="${name}"] { background: ${background}; color: ${text}; }`,
      ),
    ].join("\n"),
  );
}

/**
 * The presentation `supports` ask for: magnification of all content, or
 * of text and of other content apart; the text appearance and spacing;
 * the colours of inverted polarity and of the line reader; one font size
 * for all text; and one column at every width.
 */
export function pnpPresentation(supports: ActiveSupports): PnpPresentation {
  // A zoom of all content stands in place of the zooms of text and of
  // other content, which apply only without it.
  const allContent = zoomOf(supports, "all-content");
  const text = allContent === undefined ? zoomOf(supports, "text") : undefined;
  const nonText =
    allContent === undefined ? zoomOf(supports, "non-text") : undefined;
  const appearanceElement = elementOf(supports, "text-appearance");
  const appearance = appearanceElement && textSettings(appearanceElement);
  const host = appearanceDeclarations(appearance, text ?? 1);
  if (allContent !== undefined) {
    host.push(
      `zoom: ${String(allContent)};`,
      `--provatia-component-item-zoom: ${String(allContent)};`,
    );
  }
  host.push(...colorDeclarations(supports));
  const lineReader = colorOf(
    elementOf(supports, "line-reader")?.getAttribute("highlight-color"),
  );
  if (lineReader !== undefined) {
    host.push(`--provatia-semantic-color-line-reader: ${lineReader};`);
  }
  if (nonText !== undefined) {
    host.push(`--provatia-component-non-text-zoom: ${String(nonText)};`);
  }
  const own = [`:host { ${host.join(" ")} }`];
  if (allContent !== undefined) {
    // The modal feedback the item renderer holds declares the zoom on its
    // own host too, and a zoom multiplies the zoom of the elements around
    // it; a rule of the root around a host overrides its `:host` rules.
    own.push("provatia-modal-feedback { zoom: 1; }");
  }
  const content: string[] = [];
  if (nonText !== undefined) {
    content.push(`img, video, svg, canvas { zoom: ${String(nonText)}; }`);
  }
  if (appearance?.uniformFontSizing === true) {
    content.push(
      "h1, h2, h3, h4, h5, h6, small, sub, sup, big { font-size: inherit; }",
    );
  }
  if (supports.names.has("layout-single-column")) {
    own.push('[part="stimuli"], .question { flex-basis: 100%; }');
    content.push(
      '.qti-layout-row [class*="qti-layout-col"], .qti-layout-row [class*="qti-layout-col"][class*="qti-layout-offset"]:first-child { float: none; width: 100%; margin-left: 0; }',
    );
  }
  return {
    own: sheetOf(own.join("\n")),
    content: sheetOf(content.join("\n")),
  };
}
