/** What stands in a text for what was left out of it. */

/**
 * What a paste may leave out of a question: "look" is any that it can have, and
 * "marked" which words the letters in its text mark.
 */
export type LeftOut =
  "picture" | "formula" | "table" | "strike" | "color" | "look" | "marked";

/**
 * What stands in a text for what was left out of it there, in each language
 * of the interface, since a text begun in one may be read in the other.
 */
const MARKS: Readonly<Record<string, LeftOut>> = {
  "[picture]": "picture",
  "[gambar]": "picture",
  "[formula]": "formula",
  "[rumus]": "formula",
  "[table]": "table",
  "[tabel]": "table",
};

/** What stands for a picture that was left out, in either language. */
export const LOST_PICTURE = "[picture]";

/** What stands for a formula that was left out, in either language. */
const LOST_FORMULA = "[formula]";

/** What stands for a table that is none of statements, in either language. */
export const LOST_TABLE = "[table]";

/**
 * `text` without the marks of what was left out, which `leftOut` takes. A sign
 * that Unicode has no character for is a piece of a formula.
 */
export function unmarked(text: string, leftOut: Set<LeftOut>): string {
  return text
    .replaceAll(/ ?\p{Co}+/gu, LOST_FORMULA)
    .replaceAll(/ ?\[[a-z]+\]/gi, (found) => {
      const kind = MARKS[found.trim().toLowerCase()];
      if (kind === undefined) {
        return found;
      }
      leftOut.add(kind);
      return "";
    })
    .replaceAll(/[^\S\n]+/g, " ")
    .trim();
}
