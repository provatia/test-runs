/**
 * A mark as it is given: with one press of a button, or typed, digit after
 * digit, with the keys. The API checks the value it is sent.
 */
import type { OutcomeToMark } from "@provatia/platform-client";

/** The most buttons that stand for the marks of an outcome. */
const MAX_BUTTONS = 11;

/**
 * The whole marks `outcome` may have, the greatest first as a rubric lists
 * them, where they are few enough for a button each; none otherwise.
 */
export function wholeMarks(outcome: OutcomeToMark): readonly number[] {
  const { minimum, maximum } = outcome;
  if (minimum === undefined || maximum === undefined) {
    return [];
  }
  const greatest = Math.floor(maximum);
  const count = greatest - Math.ceil(minimum) + 1;
  return count < 1 || count > MAX_BUTTONS
    ? []
    : Array.from({ length: count }, (_, index) => greatest - index);
}

/**
 * The mark of an outcome after the key `key`, when `typed` was given before,
 * or `undefined` for a key that types none. A digit goes after those typed,
 * and starts another mark where the one typed would lie beyond the range, so
 * that 3 and then 5 are 5 of 5, and 1 and then 5 are 15 of 20.
 */
export function afterKey(
  { base_type: type, minimum = -Infinity, maximum = Infinity }: OutcomeToMark,
  typed: string,
  key: string,
): string | undefined {
  const hasDecimals = /[.,]/.test(typed);
  if (key === "Backspace") {
    return typed.slice(0, -1);
  }
  if (/^\d$/.test(key)) {
    const longer = `${typed}${key}`.replace(/^(-?)0(?=\d)/, "$1");
    // More digits lead away from zero alone: 1 of 100 to 200 may become 150.
    const isBeyond =
      !hasDecimals &&
      (longer.startsWith("-")
        ? Number(longer) < minimum
        : Number(longer) > maximum);
    return isBeyond ? key : longer;
  }
  if (key === "-") {
    return minimum < 0 ? "-" : undefined;
  }
  return (key === "." || key === ",") && type === "float" && !hasDecimals
    ? `${typed}${/\d$/.test(typed) ? "" : "0"}${key}`
    : undefined;
}
