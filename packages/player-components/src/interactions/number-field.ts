import type { Words } from "./interaction-element.js";
import { twoNumbers, writtenNumber } from "./text-response.js";

/**
 * A number whose text a question compares, after its sign: its digits, with a
 * mark before the decimals or without; those decimals alone; or its thousands
 * parted by one mark or a space, and its decimals after another mark. The
 * patterns of `crates/provatia-authoring/src/questions/typed.rs` know neither
 * zeros alone before the first mark of thousands, nor the Arabic mark before
 * decimals after thousands parted by points, so that such a text would score
 * nothing: `crates/provatia-authoring/tests/numbers.json` holds both to the
 * same numbers.
 */
const NUMBER =
  /^(\d+[.,\u066b]?\d*|[.,\u066b]\d+|(?!0+\D|\d+\.[^\u066b]*\u066b)\d{1,3}([., \u066c])\d{3}(\2\d{3})*((?!\2)[.,\u066b]\d*)?)$/;

/** White space that no pattern of a number takes, such as a thin space. */
const OTHER_SPACE = /[^\S ]/;

/** The digits of full width, of Arabic, and of Persian and Urdu. */
const DIGITS = /[\uff10-\uff19\u0660-\u0669\u06f0-\u06f9]/g;

/** The other forms of full width that a number is written with. */
const MARKS = /[\uff0b\uff0c\uff0e]/g;

/**
 * Whether the text interaction `text`, whose response has the base type
 * `baseType`, is a field for the text of a number, so that a decimal comma
 * counts as a point does (`conformance/interpretations.md` INT-161).
 */
export function isNumberField(text: Element, baseType?: string): boolean {
  return (
    baseType === "string" &&
    text.matches('qti-text-entry-interaction[data-takes="number"]')
  );
}

/**
 * Why a field for the text of a number does not take what is `typed`, in words
 * for the candidate: it is no number, or it may be one of two, since a point
 * and a comma each part thousands in one language and stand before decimals
 * in another. `undefined` for a number, and for nothing.
 */
export function refusalOfNumber(typed: string): Words | undefined {
  const text = writtenNumber(typed)
    // The last four bits of each of these digits are its value.
    .replaceAll(DIGITS, (digit) => String(digit.charCodeAt(0) & 15))
    .replaceAll(MARKS, (mark) => mark.normalize("NFKC"));
  const two = twoNumbers(text.replace(",", "."));
  return two !== undefined
    ? ({ strings }) => strings.answer.twoNumbers(...two)
    : text === "" ||
        (!OTHER_SPACE.test(typed) && NUMBER.test(text.replace(/^[+-] */, "")))
      ? undefined
      : ({ strings }) => strings.answer.notNumber;
}
