import { css, unsafeCSS } from "lit";

/** The steps of the document's margins and paddings. */
const SPACES = ["0", "0.25rem", "0.5rem", "1rem", "1.5rem", "3rem"] as const;

/**
 * The sides a margin or a padding class names, by its letter: none for all
 * four, and left and right for start and end, as {@link SHARED_CSS} says.
 */
const SIDES = {
  "": [""],
  "x-": ["-right", "-left"],
  "y-": ["-top", "-bottom"],
  "t-": ["-top"],
  "b-": ["-bottom"],
  "s-": ["-left"],
  "e-": ["-right"],
} as const;

/** The heights and widths in quarters of a root font size. */
const LENGTHS = [
  0.5, 1, 1.5, 2, 2.5, 3, 3.5, 4, 5, 6, 7, 8, 9, 10, 11, 12, 14, 16, 20, 24, 28,
  32, 36, 40, 44, 48, 52, 56, 60, 64, 72, 80, 96,
];

/** The indents of a text, in the same quarters. */
const INDENTS = [
  0.5, 1, 1.5, 2, 2.5, 3, 3.5, 4, 5, 6, 7, 8, 12, 16, 20, 24, 28, 32,
];

/** The counter styles the document names a list class for. */
const LIST_STYLES = `
  none disc circle square decimal decimal-leading-zero lower-alpha
  upper-alpha lower-roman upper-roman lower-latin upper-latin lower-greek
  arabic-indic armenian lower-armenian upper-armenian bengali cambodian
  simp-chinese-formal simp-chinese-informal trad-chinese-formal
  trad-chinese-informal cjk-ideographic cjk-heavenly-stem cjk-earthly-branch
  devanagari ethiopic-halehame-ti-er ethiopic-halehame-ti-et
  ethiopic-halehame-am ethiopic-halehame georgian gujarati gurmukhi hangul
  hangul-consonant hebrew hiragana hiragana-iroha khmer korean-hangul-formal
  korean-hanja-formal korean-hanja-informal lao malayalam mongolian myanmar
  oriya persian thai tibetan telugu urdu
`;

/** The rules of `qti-<property>-<step>` for margins or paddings. */
function spacing(
  property: "margin" | "padding",
  steps: readonly (readonly [string, string])[],
): string {
  return Object.entries(SIDES)
    .flatMap(([letter, sides]) =>
      steps.map(
        ([name, value]) =>
          `.qti-${property}-${letter}${name} { ${sides
            .map((side) => `${property}${side}: ${value} !important;`)
            .join(" ")} }`,
      ),
    )
    .join("\n");
}

/** The rules of `qti-<property>-<n>` for lengths of n quarters, 1p5 for 1.5. */
function lengths(property: string, quarters: readonly number[]): string {
  return [
    `.qti-${property}-0 { ${property}: 0; }`,
    `.qti-${property}-px { ${property}: 1px; }`,
    ...quarters.map(
      (n) =>
        `.qti-${property}-${String(n).replace(".", "p")} { ${property}: ${String(n / 4)}rem; }`,
    ),
  ].join("\n");
}

/** The rules of `qti-<property>-<n>-<of>` for parts of the container. */
function fractions(property: string, parts: readonly number[]): string {
  return parts
    .flatMap((of) =>
      Array.from({ length: of - 1 }, (_, index) => index + 1).map(
        (n) =>
          `.qti-${property}-${String(n)}-${String(of)} { ${property}: ${String((n * 100) / of)}%; }`,
      ),
    )
    .join("\n");
}

/**
 * The columns of a layout row: twelve, `gutter` apart, one `column` wide,
 * both parts of the row's width in which twelve columns and eleven gutters
 * fill it.
 */
function columns(column: number, gutter: number): string {
  const percent = (value: number) =>
    `${String((value * 100) / (12 * column + 11 * gutter))}%`;
  // From 11 down, the document's order, in which the gallery shows them.
  const counts = Array.from({ length: 11 }, (_, index) => 11 - index);
  return [
    `.qti-layout-row [class*="qti-layout-col"] { display: block; width: 100%; min-height: 30px; box-sizing: border-box; float: left; margin-left: ${percent(gutter)}; }`,
    ...counts.map(
      (n) =>
        `.qti-layout-row .qti-layout-col${String(n)} { width: ${percent(n * (column + gutter) - gutter)}; }`,
    ),
    ...counts.flatMap((n) => [
      `.qti-layout-row .qti-layout-offset${String(n)} { margin-left: ${percent(n * (column + gutter) + gutter)}; }`,
      `.qti-layout-row .qti-layout-offset${String(n)}:first-child { margin-left: ${percent(n * (column + gutter))}; }`,
    ]),
  ].join("\n");
}

/**
 * The classes of section 2, "Shared CSS", of the QTI 3 Standardized Shared
 * Vocabulary and CSS Classes, 1.0, of 18 December 2023, which the content
 * styles hold first, so every root that holds content adopts them. Their
 * values are the document's, which is why `scripts/check-component-styles.ts`
 * exempts this module. Where the document leaves a look to the delivery
 * platform, the content styles give it with design tokens: the border of
 * `qti-bordered` and the well of `qti-well`; the line of `qti-underline`
 * takes the colour of the text.
 *
 * Where these rules depart from the document's stylesheet:
 *
 * - A layout row takes the rules the document gives a row of its fluid
 *   container, `.container-fluid`, wherever it is: content is laid out in
 *   the item renderer's region, which is narrower than the page beside a
 *   stimulus. The rules of `.container`, `.container-fluid`, and `body`,
 *   which name no class of the vocabulary, are left out, and so is a rule
 *   inside a media query that repeats one already in effect.
 * - A declaration prefixed `-webkit-`, `-moz-`, or `-ms-` is left out, as
 *   the standard declaration after it replaces it, and so is one whose
 *   name starts with `*`, which is no property name, so a browser drops it.
 * - `qti-text-indent-<n>`, `qti-writing-mode-vertical-tb`, and the classes
 *   `qti-float-clear-<side>` follow the readings of INT-062.
 *
 * The margin and padding classes of start and end keep the physical sides
 * the document gives under its comments "For margin Start LTR", "For
 * margin End LTR", "For padding Start LTR", and "For padding End LTR",
 * left for start and right for end. The document states no rule for
 * horizontal right-to-left text: it names right-to-left only for the
 * vertical writing mode of sections 1.2.2.3 and 1.2.3.4. In `dir="rtl"`
 * content, `qti-margin-s-<n>` therefore sets the margin at the end of the
 * line.
 */
export const SHARED_CSS = css`
  /* 2.1 Display CSS */
  .qti-display-inline {
    display: inline;
  }
  .qti-display-inline-block {
    display: inline-block;
  }
  .qti-display-block {
    display: block;
  }
  .qti-display-flex {
    display: flex;
  }
  .qti-display-inline-flex {
    display: inline-flex;
  }
  .qti-display-grid {
    display: grid;
  }
  .qti-display-inline-grid {
    display: inline-grid;
  }
  .qti-display-table {
    display: table;
  }
  .qti-display-table-cell {
    display: table-cell;
  }
  .qti-display-table-row {
    display: table-row;
  }
  .qti-display-list-item {
    display: list-item;
  }
  .qti-display-inherit {
    display: inherit;
  }
  .qti-hidden {
    display: none;
  }
  .qti-visually-hidden {
    position: fixed !important;
    overflow: hidden;
    clip: rect(1px 1px 1px 1px);
    height: 1px;
    width: 1px;
    border: 0;
    margin: -1px;
  }

  /* 2.2 Special Flex Styles */
  .qti-flex-direction-column {
    flex-direction: column;
  }
  .qti-flex-direction-row {
    flex-direction: row;
  }
  .qti-flex-grow-1 {
    flex-grow: 1;
  }
  .qti-flex-grow-0 {
    flex-grow: 0;
  }

  /* 2.3 Margin CSS */
  ${unsafeCSS(
    spacing("margin", [
      ...SPACES.map((value, step) => [String(step), value] as const),
      ["auto", "auto"],
    ]),
  )}

  /* 2.4 Padding CSS */
  ${unsafeCSS(
    spacing(
      "padding",
      SPACES.map((value, step) => [String(step), value]),
    ),
  )}

  /* 2.5 Horizontal Alignment */
  .qti-align-left {
    text-align: left;
  }
  .qti-align-center {
    text-align: center;
  }
  .qti-align-right {
    text-align: right;
  }

  /* 2.6 Vertical alignment */
  .qti-valign-top {
    vertical-align: top;
  }
  .qti-valign-middle {
    vertical-align: middle;
  }
  .qti-valign-baseline {
    vertical-align: baseline;
  }
  .qti-valign-bottom {
    vertical-align: bottom;
  }

  /* 2.7 Height styles */
  ${unsafeCSS(lengths("height", LENGTHS))}
  ${unsafeCSS(fractions("height", [2, 3, 4, 5, 6]))}
  .qti-height-auto {
    height: auto;
  }
  .qti-height-full {
    height: 100%;
  }

  /* 2.8 Width Styles */
  ${unsafeCSS(lengths("width", LENGTHS))}
  .qti-width-auto {
    width: auto;
  }
  ${unsafeCSS(fractions("width", [2, 3, 4, 5, 6, 12]))}
  .qti-width-full,
  .qti-fullwidth {
    width: 100%;
  }

  /* 2.9 Text Indent Styles */
  ${unsafeCSS(lengths("text-indent", INDENTS))}

  /* 2.10 List Styles */
  ${unsafeCSS(
    LIST_STYLES.trim()
      .split(/\s+/)
      .map(
        (name) => `.qti-list-style-type-${name} { list-style-type: ${name}; }`,
      )
      .join("\n"),
  )}

  /* 2.11 Layout */
  .qti-layout-row {
    width: 100%;
    margin-left: 0;
  }
  .qti-layout-row:before,
  .qti-layout-row:after {
    display: table;
    content: "";
    line-height: 0;
  }
  .qti-layout-row:after {
    clear: both;
  }
  .qti-layout-row [class*="qti-layout-col"]:first-child {
    margin-left: 0;
  }
  .qti-layout-row .qti-layout-col12 {
    width: 100%;
  }
  /* After the rule of a first column, which its offset outweighs. */
  ${unsafeCSS(columns(60, 20))}
  @media (max-width: 767px) {
    .qti-layout-row [class*="qti-layout-col"] {
      float: none;
      display: block;
      width: 100%;
      margin-left: 0;
      box-sizing: border-box;
    }
    .qti-layout-row [class*="offset"]:first-child {
      margin-left: 0;
    }
  }
  @media (min-width: 768px) and (max-width: 979px) {
    ${unsafeCSS(columns(42, 20))}
  }
  @media (min-width: 1200px) {
    ${unsafeCSS(columns(70, 30))}
  }

  /* 2.12 Other QTI 3 Presentation Utilities */
  .qti-underline {
    text-decoration: underline;
  }
  .qti-italic {
    font-style: italic;
  }

  /* 2.13 Writing Mode Classes */
  .qti-writing-mode-vertical-rl {
    writing-mode: vertical-rl;
  }
  .qti-writing-mode-vertical-lr {
    writing-mode: vertical-lr;
  }
  .qti-writing-mode-horizontal-tb,
  .qti-writing-mode-vertical-tb {
    writing-mode: horizontal-tb;
  }

  /* 2.14 Float Classes */
  .qti-float-left {
    float: left;
  }
  .qti-float-right {
    float: right;
  }
  .qti-float-none {
    float: none;
  }
  .qti-float-clearfix::after {
    content: "";
    clear: both;
    display: table;
  }
  .qti-float-clear-left {
    clear: left;
  }
  .qti-float-clear-right {
    clear: right;
  }
  .qti-float-clear-both {
    clear: both;
  }

  /* 2.15 Text Orientation Classes */
  .qti-text-orientation-upright {
    text-orientation: upright;
  }

  /* 2.16 Text Combine Upright Classes */
  .qti-text-combine-upright-all {
    text-combine-upright: all;
  }
`;

/**
 * The numbers n of the classes `qti-input-width-<n>` that the table of
 * section 1.2 of the same document lists (INT-062).
 */
export const INPUT_WIDTH_CHARACTERS = [
  1, 2, 3, 4, 6, 10, 15, 20, 25, 30, 35, 40, 45, 50, 72,
] as const;

/**
 * The width sections 1.2.2.1, 1.2.4.3, and 1.2.7.1 of the same document
 * give `qti-input-width-<n>`, at least n characters, to a gap and to the
 * component of a text entry or an inline choice interaction, whose field
 * fills it. The width stays at least that of a target of the least size,
 * and at most that of the container. The content styles hold these rules
 * last, so that a class widens a gap whose least width they set with the
 * same specificity.
 */
export const INPUT_WIDTHS = unsafeCSS(
  INPUT_WIDTH_CHARACTERS.map(
    (characters) => `.qti-input-width-${String(characters)} {
  min-width: min(100%, max(var(--provatia-semantic-size-target), ${String(characters)}ch));
}`,
  ).join("\n"),
);

/**
 * Gives `container`, the element that holds the choices of `interaction`,
 * the width its `data-choices-container-width` declares in CSS pixels, as
 * sections 1.2.4.2 and 1.2.9.4 of the same document define it, but no
 * wider than its own container, as the widths of the inputs are; a value
 * that is no positive number declares no width.
 */
export function applyChoicesContainerWidth(
  interaction: Element,
  container: HTMLElement,
): void {
  const width = Number(
    interaction.getAttribute("data-choices-container-width") ?? "",
  );
  container.style.width = width > 0 ? `min(100%, ${String(width)}px)` : "";
}
