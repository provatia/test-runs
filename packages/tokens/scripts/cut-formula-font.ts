/**
 * Cuts Noto Sans Math to the characters of formulas, as
 * `assets/formulas.woff2`, which is committed. A browser takes any other
 * character of a formula from a font of the device. It keeps the font's
 * names, its licence among them.
 *
 * Usage, once `crates/provatia-platform/fonts/fetch-fonts.sh --formulas` has
 * fetched the font: `node scripts/cut-formula-font.ts`.
 */
import { readFile, writeFile } from "node:fs/promises";
import subsetFont from "subset-font";

/** The font, as its project publishes it. */
const SOURCE = new URL(
  "../../../crates/provatia-platform/fonts/fetched/NotoSansMath-Regular.ttf",
  import.meta.url,
);

/** The blocks of Unicode kept, each from its first character to its last. */
const BLOCKS: readonly (readonly [first: number, last: number])[] = [
  // Basic Latin, and Latin-1 Supplement.
  [0x20, 0x7e],
  [0xa0, 0xff],
  // Combining Diacritical Marks, and Greek and Coptic.
  [0x300, 0x3ff],
  // General Punctuation to Miscellaneous Technical, with the arrows, the
  // mathematical operators, and the parts of tall brackets.
  [0x2000, 0x23ff],
  // Miscellaneous Mathematical Symbols-A, and Supplemental Arrows-A.
  [0x27c0, 0x27ff],
  // Supplemental Arrows-B to Miscellaneous Symbols and Arrows.
  [0x2900, 0x2bff],
  // Mathematical Alphanumeric Symbols, the italic letters among them.
  [0x1d400, 0x1d7ff],
];

/** The licence, and where it stands, among the names of a font. */
const LICENCE_NAMES = [13, 14];

const text = BLOCKS.flatMap(([first, last]) =>
  Array.from({ length: last - first + 1 }, (_, index) =>
    String.fromCodePoint(first + index),
  ),
).join("");
await writeFile(
  new URL("../assets/formulas.woff2", import.meta.url),
  await subsetFont(await readFile(SOURCE), text, {
    targetFormat: "woff2",
    preserveNameIds: LICENCE_NAMES,
  }),
);
