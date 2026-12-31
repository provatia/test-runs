import type { Supports } from "@provatia/kernel-client";

import { computerRead } from "./active-supports.js";
import type { PnpDocument } from "./pnp-document.js";

/**
 * The supports that a toggle turns on and off, by the names of their elements
 * in a PNP document, in the order the complete player offers them; and, by the
 * name of its reading type, the `spoken` of a candidate whose own screen reader
 * speaks, for whom recordings wait.
 */
const TOGGLED_SUPPORTS = [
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
  "screen-reader",
  "spell-checker-on-screen",
  "note-taking-on-screen",
] as const;

/** A support that a toggle turns on and off, one of {@link TOGGLED_SUPPORTS}. */
export type ToggledSupport = (typeof TOGGLED_SUPPORTS)[number];

/** The name in a PNP document of the element that `support` turns on and off. */
export function elementNameOf(support: ToggledSupport): string {
  return support === "screen-reader" ? "spoken" : support;
}

/**
 * The supports that a candidate turns on and off with a toggle each: those of
 * {@link TOGGLED_SUPPORTS} that `supports` lists as active or offered, in that
 * order, `spoken` as `screen-reader` unless the reading type of `document` is
 * `computer-read-aloud`. The kernel lists a prohibited support as neither.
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
  const isReadAloud = computerRead(document) !== undefined;
  return TOGGLED_SUPPORTS.filter(
    (support) =>
      named.has(elementNameOf(support)) &&
      (elementNameOf(support) !== "spoken" ||
        (support === "spoken") === isReadAloud),
  );
}
