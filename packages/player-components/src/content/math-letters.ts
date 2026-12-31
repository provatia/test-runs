/**
 * The letters of mathematics: of another alphabet than the plain ones, and with
 * another meaning, as a bold 𝐯 is a vector beside its length v.
 */
import { heldFor } from "./response-values.js";

/**
 * The alphabets of Unicode's block "Mathematical Alphanumeric Symbols": where
 * the first letter of the first one stands, the characters of each, in order,
 * and the `mathvariant` of each, which follow one another without a gap.
 */
const ALPHABETS = [
  [
    0x1d400,
    "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz",
    "bold italic bold-italic script bold-script fraktur double-struck bold-fraktur sans-serif bold-sans-serif sans-serif-italic sans-serif-bold-italic monospace",
  ],
  [
    0x1d6a8,
    "ΑΒΓΔΕΖΗΘΙΚΛΜΝΞΟΠΡϴΣΤΥΦΧΨΩ∇αβγδεζηθικλμνξοπρςστυφχψω∂ϵϑϰϕϱϖ",
    "bold italic bold-italic bold-sans-serif sans-serif-bold-italic",
  ],
  [
    0x1d7ce,
    "0123456789",
    "bold double-struck sans-serif bold-sans-serif monospace",
  ],
] as const;

/** The letters that Unicode had before the block, whose places there are empty. */
const EARLIER: Readonly<Record<string, string>> = {
  italic: "ℎ",
  script: "ℬℰℱℋℐℒℳℛℯℊℴ",
  fraktur: "ℭℌℑℜℨ",
  "double-struck": "ℂℍℕℙℚℝℤ",
};

/** The `mathvariant` stated for `element` of a formula, there or around it. */
export function variantOf(element: Element): string {
  return element.closest("[mathvariant]")?.getAttribute("mathvariant") ?? "";
}

/**
 * Whether `element`, a token of a formula, stays in the letters it is typed in,
 * which a screen reader knows: a word of text, but in an alphabet that means
 * something of its own, and a single italic `mi`, which a browser slants.
 */
export function isAsTyped(element: Element): boolean {
  const isLetter = Array.from(element.textContent.trim()).length === 1;
  return isLetter
    ? element.localName === "mi" && variantOf(element) === "italic"
    : element.localName === "mtext" &&
        !/script|fraktur|struck/.test(variantOf(element));
}

/** `character` in the alphabet of `variant`; plain where that has none. */
function letterOf(character: string, variant: string): string {
  for (const earlier of heldFor(EARLIER, variant) ?? "") {
    if (earlier.normalize("NFKC") === character) {
      return earlier;
    }
  }
  for (const [start, characters, variants] of ALPHABETS) {
    const alphabet = variants.split(" ").indexOf(variant);
    const place = characters.indexOf(character);
    if (alphabet >= 0 && place >= 0) {
      return String.fromCodePoint(start + alphabet * characters.length + place);
    }
  }
  return character;
}

/**
 * What `element`, a token of a formula, shows: its text, in the characters of
 * the `mathvariant` stated for it, unless it {@link isAsTyped}.
 */
export function lettersOf(element: Element): string {
  return isAsTyped(element)
    ? element.textContent
    : Array.from(element.textContent, (character) =>
        letterOf(character, variantOf(element)),
      ).join("");
}
