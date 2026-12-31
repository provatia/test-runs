/**
 * What of the QTI 3 Standardized Shared Vocabulary and CSS Classes the first
 * item may need: the classes of its section 2 that hide a text or mark a word,
 * the loading of the others, which few items name, from `later-shared-css.ts`,
 * and what several interactions share of its section 1.
 */
import { css } from "lit";

/**
 * The classes that hide a text, which is not to be seen while the others load,
 * and those that mark a word, which a question may be about.
 */
export const FIRST_SHARED_CSS = css`
  /* 2.1 Display CSS */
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

  /* 2.12 Other QTI 3 Presentation Utilities */
  .qti-underline {
    text-decoration: underline;
    text-underline-position: under;
  }
  .qti-italic {
    font-style: italic;
  }
`;

/**
 * The stylesheet of the other classes, which every root that holds content
 * adopts: empty until `later-shared-css.ts` loads, which gives it its rules.
 * Until then content shows without its layout, since holding it back would keep
 * a candidate whose line is slow or cut from reading it.
 */
export const LATER_SHARED_SHEET = new CSSStyleSheet();

/** The stylesheet of the widths of an input, as {@link LATER_SHARED_SHEET}. */
export const LATER_WIDTHS_SHEET = new CSSStyleSheet();

/** How the name of each class whose rules load later begins. */
const LATER_CLASS =
  /\bqti-(?:align|display|flex|float|fullwidth|height-(?!lines)|input-width|layout|list|margin|padding|text|valign|width|writing-mode)/;

/**
 * Whether an element of `nodes`, or one within them, names a class whose rules
 * load later.
 */
export function namesLaterClass(nodes: Iterable<Node>): boolean {
  return [...nodes].some(
    (node) =>
      node instanceof Element &&
      [node, ...node.querySelectorAll("[class]")].some((element) =>
        LATER_CLASS.test(element.getAttribute("class") ?? ""),
      ),
  );
}

/** Loads the rules of the classes that load later. */
export function loadLaterSharedCss(): Promise<unknown> {
  return import("./later-shared-css.js");
}

/**
 * The numbers n of the classes `qti-input-width-<n>` that the table of
 * section 1.2 of the document lists (INT-062).
 */
export const INPUT_WIDTH_CHARACTERS = [
  1, 2, 3, 4, 6, 10, 15, 20, 25, 30, 35, 40, 45, 50, 72,
] as const;

/**
 * Gives `container`, the element that holds the choices of `interaction`,
 * the width its `data-choices-container-width` declares in CSS pixels, as
 * sections 1.2.4.2 and 1.2.9.4 of the document define it, but no
 * wider than its own container, as the widths of the inputs are; a value
 * that is no positive number declares no width.
 */
export function applyChoicesContainerWidth(
  interaction: Element,
  container: ElementCSSInlineStyle,
): void {
  const width = Number(
    interaction.getAttribute("data-choices-container-width") ?? "",
  );
  container.style.width = width > 0 ? `min(100%, ${String(width)}px)` : "";
}
