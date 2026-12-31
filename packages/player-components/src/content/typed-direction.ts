import { nothing } from "lit";

/** A letter of the scripts that `direction.ts` names. */
const RIGHT_TO_LEFT =
  /[\p{Script=Adlm}\p{Script=Arab}\p{Script=Hebr}\p{Script=Mand}\p{Script=Nkoo}\p{Script=Rohg}\p{Script=Syrc}\p{Script=Thaa}]/u;

/**
 * The `dir` of what shows `text`, which a candidate wrote in a language that
 * nobody states: the direction of its first letter. It has none, and so runs as
 * what is around it, without a letter, and where a text from right to left
 * begins with a word of another script: `auto` would have an Arabic answer that
 * begins with "DNA" run from left to right.
 */
export function typedDirection(text: string): "ltr" | "rtl" | typeof nothing {
  const [first] = /\p{L}/u.exec(text) ?? [];
  if (first === undefined) {
    return nothing;
  }
  if (RIGHT_TO_LEFT.test(first)) {
    return "rtl";
  }
  return RIGHT_TO_LEFT.test(text) ? nothing : "ltr";
}
