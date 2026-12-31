/**
 * The fonts that draw signs in the place of letters: a document has the code
 * of a letter there, and only its font says which sign that is.
 */

/**
 * The signs of Symbol from each code on, by the table of Unicode
 * (`MAPPINGS/VENDORS/ADOBE/symbol.txt`). The codes of it that are left out,
 * but for the space, draw a piece of a sign, such as the upper half of a
 * bracket.
 */
const SYMBOL = [
  [0x21, "!∀#∃%&∋()∗+,−./0123456789:;<=>?≅ΑΒΧΔΕΦΓΗΙϑΚΛΜΝΟΠΘΡΣΤΥςΩΞΨΖ[∴]⊥_"],
  [0x61, "αβχδεφγηιϕκλμνοπθρστυϖωξψζ{|}∼"],
  [0xa0, "€ϒ′≤⁄∞ƒ♣♦♥♠↔←↑→↓°±″≥×∝∂•÷≠≡≈…"],
  [0xbf, "↵ℵℑℜ℘⊗⊕∅∩∪⊃⊇⊄⊂⊆∈∉∠∇®©™∏√⋅¬∧∨⇔⇐⇑⇒⇓◊⟨®©™∑"],
  [0xf1, "⟩∫⌠"],
  [0xf5, "⌡"],
] as const;

/**
 * The signs of the other fonts that a paper has: ticks, boxes, bullets, and
 * arrows.
 */
const DRAWN = {
  wingdings: {
    ...{ 0x6c: "●", 0x6e: "■", 0x6f: "□", 0x70: "□", 0x71: "□", 0x72: "□" },
    ...{ 0x9f: "•", 0xa1: "○", 0xa2: "○", 0xa7: "▪", 0xa8: "□", 0xd8: "➢" },
    ...{ 0xdf: "←", 0xe0: "→", 0xe1: "↑", 0xe2: "↓", 0xe8: "→" },
    ...{ 0xef: "⇦", 0xf0: "⇨", 0xf1: "⇧", 0xf2: "⇩" },
    ...{ 0xfb: "✗", 0xfc: "✓", 0xfd: "☒", 0xfe: "☑" },
  },
  "wingdings 2": {
    ...{ 0x2a: "□", 0x30: "□", 0x4f: "✗", 0x50: "✓", 0x51: "☒", 0x52: "☑" },
    ...{ 0x53: "☒", 0x54: "☒", 0x81: "○", 0x97: "●", 0x99: "○", 0xa3: "□" },
  },
  webdings: { 0x3d: "●", 0x61: "✓", 0x63: "□", 0x67: "■", 0x72: "✗" },
};

/** The sign of each code, by the name of the font in small letters. */
const FONTS: ReadonlyMap<string, ReadonlyMap<number, string>> = new Map([
  [
    "symbol",
    new Map(
      SYMBOL.flatMap(([from, signs]) =>
        Array.from(signs, (sign, index): [number, string] => [
          from + index,
          sign,
        ]),
      ),
    ),
  ],
  ...Object.entries(DRAWN).map(
    ([font, signs]): [string, ReadonlyMap<number, string>] => [
      font,
      new Map(
        Object.entries(signs).map(([code, sign]) => [Number(code), sign]),
      ),
    ],
  ),
]);

/** Where the codes of such a font stand that a document keeps from letters. */
const PRIVATE = 0xf000;

/** The space of each such font, where a document keeps it from letters. */
export const SPACE = "\uf020";

/**
 * What `words` show in the font `family`. A sign that Unicode has no character
 * for keeps a private one, by which the reader knows that something is there.
 */
export function shownIn(words: string, family: string): string {
  const [first = ""] = family.split(",", 1);
  const signs = FONTS.get(first.replaceAll(/["']/g, "").trim().toLowerCase());
  const spaced = words.replaceAll(SPACE, " ");
  return signs === undefined
    ? spaced
    : spaced.replaceAll(/[!-~\u00a1-\u00ff\uf021-\uf0ff]/g, (character) => {
        const code = character.charCodeAt(0) % 0x100;
        return signs.get(code) ?? String.fromCharCode(PRIVATE + code);
      });
}
