import { BUTTON } from "@provatia/tokens/parts/button";
import { FOCUS } from "@provatia/tokens/parts/focus";
import { FORMULA } from "@provatia/tokens/parts/formula";
import { GRID } from "@provatia/tokens/parts/grid";
import { css, type CSSResultOrNative } from "lit";

import { LANGUAGE_FONTS } from "./language-fonts.js";
import { PICTURE } from "./picture-styles.js";
import {
  FIRST_SHARED_CSS,
  LATER_SHARED_SHEET,
  LATER_WIDTHS_SHEET,
} from "./shared-css.js";

/** A stylesheet of the rules `text`. */
export function sheetOf(text: string): CSSStyleSheet {
  const sheet = new CSSStyleSheet();
  sheet.replaceSync(text);
  return sheet;
}

/**
 * The styles every rendering of content takes, in the item renderer's shadow
 * root and in each a document of its own is shown in. Of the shared CSS
 * classes, those that hide a text or mark a word come after the others, which
 * load with the first content that names one, as the widths of an input at the
 * end do.
 */
export const CONTENT_STYLES = [
  FOCUS,
  BUTTON,
  FORMULA,
  GRID,
  PICTURE,
  LANGUAGE_FONTS,
  LATER_SHARED_SHEET,
  FIRST_SHARED_CSS,
  css`
    :host {
      overflow-wrap: break-word;
    }
    /* What is soon there is not announced: on a fast network it would only
       flash. */
    .provatia-awaited {
      background: var(--provatia-semantic-color-surface-default);
      color: var(--provatia-semantic-color-text-muted);
      animation: var(--provatia-semantic-motion-duration-wait) provatia-awaited
        step-end;
    }
    @keyframes provatia-awaited {
      from {
        visibility: hidden;
      }
    }
    /* Its number stands at the side where the list leaves no room, and has
       there what a browser leaves at the other. */
    :is(ol, ul):dir(ltr) > li:dir(rtl),
    :is(ol, ul):dir(rtl) > li:dir(ltr) {
      margin-inline-start: var(--provatia-semantic-space-gap-section);
    }
    img,
    audio,
    video {
      max-width: 100%;
    }
    /* In its proportions where its box is narrower than the width it states.
       Chrome gives the controls of an audio a height of its own, and none where
       a style asks for that of the recording. */
    :is(img, video):where([width], :not([height])) {
      height: auto;
    }
    img:where([height]:not([width])) {
      object-fit: contain;
    }
    /* In the font of the words beside them. */
    provatia-media-start,
    provatia-volume-control {
      font-family: inherit;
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
      color: var(--provatia-semantic-color-text-default);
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
      color: var(--provatia-semantic-color-text-default);
    }
    .qti-unselected-hidden .qti-hottext[role]:not([aria-checked="true"]) {
      border-block-end-color: transparent;
    }
    .qti-hottext[data-refused] {
      color: var(--provatia-semantic-color-text-disabled);
      cursor: not-allowed;
    }
    .qti-hottext[data-refused]:not([aria-checked="true"]) {
      background: var(--provatia-semantic-color-surface-default);
    }
    /* The system's colours replace every other. */
    @media (forced-colors: active) {
      .qti-hottext[data-refused] {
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
      color: var(--provatia-semantic-color-text-default);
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
  LATER_WIDTHS_SHEET,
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
