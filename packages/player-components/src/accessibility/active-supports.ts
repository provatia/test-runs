import type { Supports } from "@provatia/kernel-client";

import {
  childText,
  type PnpDocument,
  positiveOf,
  readPnpDocument,
} from "./pnp-document.js";

/**
 * The supports turned on for a candidate, which the components apply with
 * the settings the candidate's PNP document gives them.
 */
export interface ActiveSupports {
  /**
   * The supports turned on, each by the name of its element in a PNP
   * document, as `magnification`.
   */
  readonly names: ReadonlySet<string>;
  /** The candidate's PNP document, which gives the supports' settings. */
  readonly document: PnpDocument;
}

/**
 * The element of the support `name` in the candidate's PNP document, whose
 * settings apply while the support is on; none while it is off.
 */
export function elementOf(
  { names, document }: ActiveSupports,
  name: string,
): Element | undefined {
  return names.has(name) ? document.elements.get(name) : undefined;
}

/** No support turned on, as for an attempt without a PNP document. */
export const NO_SUPPORTS: ActiveSupports = {
  names: new Set(),
  document: readPnpDocument(undefined),
};

/**
 * The supports the components apply, by the names of their elements in a
 * PNP document, in the order the complete player offers them: a candidate
 * turns each on and off when the PNP document activates it or offers it
 * as an option.
 */
const APPLIED_SUPPORTS = [
  "magnification",
  "text-appearance",
  "high-contrast",
  "invert-display-polarity",
  "layout-single-column",
  "line-reader",
  "answer-masking",
  "captions",
  "long-description",
  "additional-directions",
  "audio-description",
  "braille",
  "glossary-on-screen",
  "keyboard-directions",
  "keyword-translation",
  "linguistic-guidance",
  "sign-language",
  "simplified-graphics",
  "simplified-language-portions",
  "tactile",
  "transcript",
  "spoken",
  "spell-checker-on-screen",
  "note-taking-on-screen",
] as const;

/**
 * The supports whose presentation `pnpPresentation` of
 * `pnp-presentation.ts` gives, whose code loads once one is turned on.
 */
export const PRESENTED_SUPPORTS = [
  "magnification",
  "text-appearance",
  "invert-display-polarity",
  "layout-single-column",
  "line-reader",
];

/** A support the components apply, one of {@link APPLIED_SUPPORTS}. */
export type AppliedSupport = (typeof APPLIED_SUPPORTS)[number];

/** Whether `support`, a support's name, is one the components apply. */
export function isAppliedSupport(support: string): support is AppliedSupport {
  return (APPLIED_SUPPORTS as readonly string[]).includes(support);
}

/**
 * The supports turned on when an attempt loads: those its PNP document,
 * `pnpDocument` as XML text, activates at initialisation, which the
 * kernel gives in `supports` less those the document prohibits, with the
 * document.
 *
 * @example
 * ```ts
 * import { initialSupports } from "@provatia/player-components";
 *
 * const supports = initialSupports(
 *   { active: ["line-reader"], offered: [], prohibited: [] },
 *   '<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0"><line-reader/><activate-at-initialization-set><line-reader/></activate-at-initialization-set></access-for-all-pnp>',
 * );
 * console.log(supports.names.has("line-reader")); // true
 * ```
 */
export function initialSupports(
  supports: Supports,
  pnpDocument: string | undefined,
): ActiveSupports {
  return {
    names: new Set(supports.active),
    document: readPnpDocument(pnpDocument),
  };
}

/**
 * The `spoken` element of `document` with the reading type
 * `computer-read-aloud`, where the player's speech synthesis reads the
 * content; none with the reading type `screen-reader`, the default, where the
 * candidate's screen reader does.
 */
function computerRead({ elements }: PnpDocument): Element | undefined {
  const spoken = elements.get("spoken");
  return childText(spoken, "reading-type") === "computer-read-aloud"
    ? spoken
    : undefined;
}

/**
 * The supports a candidate turns on and off: those of `supports` the
 * components apply that the PNP document `document` activates at
 * initialisation or offers as an option, in the order of
 * {@link APPLIED_SUPPORTS}. The kernel names a prohibited support in
 * neither set. `spoken` is one only where the document's reading type is
 * `computer-read-aloud`, since a screen reader speaks otherwise, and
 * `magnification` only where the document gives a `zoom-amount`, which
 * the PNP XSD gives no default.
 *
 * @example
 * ```ts
 * import {
 *   readPnpDocument,
 *   toggledSupports,
 * } from "@provatia/player-components";
 *
 * const toggled = toggledSupports(
 *   { active: [], offered: ["line-reader"], prohibited: [] },
 *   readPnpDocument(undefined),
 * );
 * console.log(toggled); // ["line-reader"]
 * ```
 */
export function toggledSupports(
  supports: Supports,
  document: PnpDocument,
): readonly AppliedSupport[] {
  const named = new Set([...supports.active, ...supports.offered]);
  return APPLIED_SUPPORTS.filter(
    (support) =>
      named.has(support) &&
      (support !== "spoken" || computerRead(document) !== undefined) &&
      (support !== "magnification" ||
        [...(document.elements.get("magnification")?.children ?? [])].some(
          (zoomed) => positiveOf(zoomed.getAttribute("zoom-amount")),
        )),
  );
}

/**
 * The `spoken` element at whose settings the player reads content aloud while
 * `supports` turn read-aloud on; none while they do not, or where the
 * candidate's screen reader speaks.
 */
export function readAloudElement({
  names,
  document,
}: ActiveSupports): Element | undefined {
  return names.has("spoken") ? computerRead(document) : undefined;
}
