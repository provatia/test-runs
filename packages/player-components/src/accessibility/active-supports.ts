import type { Supports } from "@provatia/kernel-client";

import {
  childText,
  type PnpDocument,
  readPnpDocument,
} from "./pnp-document.js";

/**
 * The supports turned on for a candidate, which the components apply with the
 * settings that the candidate chose or their PNP document gives.
 */
export interface ActiveSupports {
  /**
   * The supports turned on, each by the name of its element in a PNP
   * document, as `magnification`.
   */
  readonly names: ReadonlySet<string>;
  /** The candidate's PNP document, which gives the supports' settings. */
  readonly document: PnpDocument;
  /**
   * The elements, by name, that give the settings the candidate chose in
   * "Display" in the place of the document's. They change how content looks and
   * nothing that is rendered, so that a recording plays on.
   */
  readonly chosen?: ReadonlyMap<string, Element>;
}

/**
 * The element whose settings the support `name` applies while it is on, as the
 * candidate chose them or else as their PNP document gives them; none while it
 * is off.
 */
export function elementOf(
  { names, document, chosen }: ActiveSupports,
  name: string,
): Element | undefined {
  return names.has(name)
    ? (chosen?.get(name) ?? document.elements.get(name))
    : undefined;
}

/** No support turned on, as for an attempt without a PNP document. */
export const NO_SUPPORTS: ActiveSupports = {
  names: new Set(),
  document: readPnpDocument(undefined),
};

/**
 * The supports whose presentation `pnp-presentation.ts` gives, which loads once
 * one is turned on.
 */
export const PRESENTED_SUPPORTS = [
  "magnification",
  "text-appearance",
  "high-contrast",
  "invert-display-polarity",
  "layout-single-column",
  "line-reader",
];

/**
 * The supports turned on when an attempt loads: those `supports` lists as
 * active, with the attempt's PNP document, `pnpDocument` as XML text.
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
export function computerRead({ elements }: PnpDocument): Element | undefined {
  const spoken = elements.get("spoken");
  return childText(spoken, "reading-type") === "computer-read-aloud"
    ? spoken
    : undefined;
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

/**
 * Whether a recording that would start by itself waits for the candidate to
 * play it while `supports` are on: where `spoken` is, and their own screen
 * reader speaks, which says where they are as a question is shown.
 */
export function holdsRecordings(supports: ActiveSupports): boolean {
  return (
    supports.names.has("spoken") && readAloudElement(supports) === undefined
  );
}
