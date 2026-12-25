/** The supports that a candidate turns on and off. */
import type { Supports } from "@provatia/kernel-client";

import { computerRead } from "./active-supports.js";
import { type PnpDocument, positiveOf } from "./pnp-document.js";

/**
 * The supports that a toggle turns on and off, by the names of their elements
 * in a PNP document, in the order the complete player offers them.
 */
const TOGGLED_SUPPORTS = [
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

/** A support that a toggle turns on and off, one of {@link TOGGLED_SUPPORTS}. */
export type ToggledSupport = (typeof TOGGLED_SUPPORTS)[number];

/**
 * The supports a candidate turns on and off: those of
 * {@link TOGGLED_SUPPORTS} that `supports` lists as active or offered, in that
 * order. The kernel lists a prohibited support as neither. `spoken` is one only
 * where the document's reading type is `computer-read-aloud`, since a screen
 * reader speaks otherwise, and
 * `magnification` only where the document gives a `zoom-amount`, which
 * the PNP XSD gives no default.
 *
 * @example
 * ```ts
 * import { initialSupports } from "@provatia/player-components";
 * import { toggledSupports } from "@provatia/player-components/supports";
 *
 * const supports = { active: [], offered: ["line-reader"], prohibited: [] };
 * const { document } = initialSupports(supports, undefined);
 * console.log(toggledSupports(supports, document)); // ["line-reader"]
 * ```
 */
export function toggledSupports(
  supports: Supports,
  document: PnpDocument,
): readonly ToggledSupport[] {
  const named = new Set([...supports.active, ...supports.offered]);
  return TOGGLED_SUPPORTS.filter(
    (support) =>
      named.has(support) &&
      (support !== "spoken" || computerRead(document) !== undefined) &&
      (support !== "magnification" ||
        [...(document.elements.get("magnification")?.children ?? [])].some(
          (zoomed) => positiveOf(zoomed.getAttribute("zoom-amount")),
        )),
  );
}
