import { BUTTON } from "@provatia/tokens/parts/button";
import { FOCUS } from "@provatia/tokens/parts/focus";
import { FORMULA } from "@provatia/tokens/parts/formula";
import { css, type CSSResultOrNative } from "lit";

import { InvalidItemMarkupError } from "../errors.js";
import { INPUT_WIDTHS, SHARED_CSS } from "./shared-css.js";

/** The namespace of QTI 3 content. */
export const QTI_NAMESPACE = "http://www.imsglobal.org/xsd/imsqtiasi_v3p0";

/** The namespace of MathML, which QTI 3 content embeds as `m3:math`. */
export const MATHML_NAMESPACE = "http://www.w3.org/1998/Math/MathML";

/** A stylesheet of the rules `text`. */
export function sheetOf(text: string): CSSStyleSheet {
  const sheet = new CSSStyleSheet();
  sheet.replaceSync(text);
  return sheet;
}

/**
 * The styles every rendering of content takes, in the item renderer's shadow
 * root and in each a document of its own is shown in: the ring of the focus,
 * the button, the font of formulas, the shared CSS classes, the player's own,
 * then the widths of the shared vocabulary. A word wider than the line goes
 * on in the next. Content in Japanese, Korean, or Arabic takes the font
 * family the tokens name for its language, so that kanji take their Japanese
 * forms, and Arabic the line height that holds its marks. Images, recordings,
 * and video fit the width of their region; `qti-bordered` and `qti-well` take
 * the look of the player's borders and sunken surfaces; the hottexts an
 * interaction makes selectable in the running text show whether they are
 * selected, and, in an interaction of the class `qti-unselected-hidden`,
 * nothing else until then but their focus; the gaps of a gap match
 * interaction show whether they are filled; the title of feedback leads its
 * text as that of a dialog does; and the content of a catalog card stands
 * apart from the content around it.
 */
export const CONTENT_STYLES = [
  FOCUS,
  BUTTON,
  FORMULA,
  SHARED_CSS,
  css`
    :host {
      overflow-wrap: break-word;
    }
    :lang(ja) {
      font-family: var(--provatia-semantic-font-family-japanese);
    }
    :lang(ko) {
      font-family: var(--provatia-semantic-font-family-korean);
    }
    :lang(ar) {
      font-family: var(--provatia-semantic-font-family-arabic);
      line-height: var(--provatia-semantic-font-line-height-arabic);
    }
    /* What is soon there is not announced: on a fast network it would only
       flash. */
    .provatia-awaited {
      color: var(--provatia-semantic-color-text-muted);
      animation: provatia-awaited
        var(--provatia-semantic-motion-duration-arrival) step-end;
    }
    @keyframes provatia-awaited {
      from {
        visibility: hidden;
      }
    }
    img,
    audio,
    video {
      max-width: 100%;
      height: auto;
    }
    .qti-bordered {
      border: var(--provatia-semantic-size-border-default) solid
        var(--provatia-semantic-color-border-default);
    }
    .qti-well {
      margin-block-end: var(--provatia-semantic-space-gap-medium);
      padding: var(--provatia-semantic-space-inset-region);
      border: var(--provatia-semantic-size-border-default) solid
        var(--provatia-semantic-color-border-subtle);
      border-radius: var(--provatia-semantic-radius-control);
      background: var(--provatia-semantic-color-surface-sunken);
    }
    .qti-hottext[role] {
      border-block-end: var(--provatia-semantic-size-border-default) dotted
        var(--provatia-semantic-color-action-default);
      cursor: pointer;
    }
    /* The underline's style and width mark the selection apart from its
       colour (WCAG 2.2 success criterion 1.4.1). */
    .qti-hottext[aria-checked="true"] {
      border-block-end: var(--provatia-semantic-size-border-selected) solid
        var(--provatia-semantic-color-selected-border);
      background: var(--provatia-semantic-color-selected-surface);
    }
    .qti-unselected-hidden .qti-hottext[role]:not([aria-checked="true"]) {
      border-block-end-color: transparent;
    }
    .qti-hottext[aria-disabled="true"] {
      color: var(--provatia-semantic-color-text-disabled);
      cursor: not-allowed;
    }
    /* The system's colours replace every other. */
    @media (forced-colors: active) {
      .qti-hottext[aria-disabled="true"] {
        color: GrayText;
      }
    }
    /* A class qti-input-width-<n>, as specific and later, widens a gap. */
    .qti-gap {
      min-width: var(--provatia-semantic-size-target);
    }
    .qti-gap[role] {
      display: inline-flex;
      box-sizing: border-box;
      align-items: center;
      min-height: var(--provatia-semantic-size-target);
      padding-inline: var(--provatia-semantic-space-inset-control);
      border: var(--provatia-semantic-size-border-default) solid
        var(--provatia-semantic-color-border-default);
      border-radius: var(--provatia-semantic-radius-control);
      background: var(--provatia-semantic-color-surface-sunken);
      cursor: pointer;
    }
    /* An empty gap has no text whose baseline it could share with the
       line, as a filled gap does, and stands at the middle of the line's
       lowercase letters. */
    .qti-gap[role]:not([data-filled]) {
      vertical-align: middle;
    }
    .qti-gap[data-filled] {
      border-color: var(--provatia-semantic-color-selected-border);
      background: var(--provatia-semantic-color-selected-surface);
    }
    /* The gap a dragged choice would fill on release. */
    .qti-gap[data-drop-target] {
      border-color: var(--provatia-semantic-color-selected-border);
      background: var(--provatia-semantic-color-selected-surface);
    }
    :is(.qti-modal-feedback, .qti-test-feedback) > h2 {
      margin: 0;
      font-size: var(--provatia-semantic-font-size-question);
      font-weight: var(--provatia-semantic-font-weight-heading);
      line-height: var(--provatia-semantic-font-line-height-heading);
    }
    [data-provatia-card] {
      display: flex;
      flex-direction: column;
      gap: var(--provatia-semantic-space-gap-small);
      margin-block: var(--provatia-semantic-space-gap-small);
      padding: var(--provatia-semantic-space-inset-control);
      border: var(--provatia-semantic-size-border-default) solid
        var(--provatia-semantic-color-border-subtle);
      border-radius: var(--provatia-semantic-radius-control);
      background: var(--provatia-semantic-color-surface-sunken);
      color: var(--provatia-semantic-color-text-default);
    }
    [data-provatia-card][hidden] {
      display: none;
    }
  `,
  INPUT_WIDTHS,
];

/** `styles` as a stylesheet a shadow root adopts. */
export function adoptable(styles: CSSResultOrNative): CSSStyleSheet {
  return styles instanceof CSSStyleSheet ? styles : sheetOf(styles.cssText);
}

/** The content styles, as the stylesheets a shadow root adopts. */
const CONTENT_SHEETS = CONTENT_STYLES.map(adoptable);

/**
 * Has `root`, a shadow root of its own that holds one document's content,
 * adopt the content styles and then `presentation`, the rules of content
 * that the candidate's supports ask for, where they ask for any.
 */
export function adoptContentStyles(
  root: ShadowRoot,
  presentation: CSSStyleSheet | undefined,
): void {
  root.adoptedStyleSheets =
    presentation === undefined
      ? CONTENT_SHEETS
      : [...CONTENT_SHEETS, presentation];
}

/**
 * The root element of the QTI document `markup`, which must be a `name`
 * element of the QTI namespace; throws an {@link InvalidItemMarkupError}
 * that names the document as `what` for any other markup.
 */
export function qtiElement(
  markup: string,
  name: string,
  what: string,
): Element {
  const parsed = new DOMParser().parseFromString(markup, "application/xml");
  // A parser that finds the XML not well formed reports it in a
  // `parsererror` element of its own namespace, not as an exception.
  const parseError = parsed.getElementsByTagName("parsererror")[0];
  if (parseError !== undefined) {
    throw new InvalidItemMarkupError(
      `${what} is not well-formed XML: ${parseError.textContent.trim()}`,
    );
  }
  const root = parsed.documentElement;
  if (root.namespaceURI !== QTI_NAMESPACE || root.localName !== name) {
    throw new InvalidItemMarkupError(`${what} is not a ${name} document`);
  }
  return root;
}

/**
 * The shadow root that `host` is given, which holds `links` and `content`
 * with the content styles, so that the stylesheets of one QTI document
 * apply to its content and to nothing else, nor others' to it.
 */
export function isolated(
  host: HTMLElement,
  links: readonly HTMLLinkElement[],
  content: Node,
): ShadowRoot {
  const root = host.attachShadow({ mode: "open" });
  root.adoptedStyleSheets = CONTENT_SHEETS;
  root.append(...links, content);
  return root;
}
