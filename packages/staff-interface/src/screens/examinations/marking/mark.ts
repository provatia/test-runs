/**
 * A mark as it is given: with one press of a button, or typed, digit after
 * digit, with the keys. The API checks the value it is sent.
 */
import type { OutcomeToMark } from "@provatia/platform-client";

/** The most buttons that stand for the marks of an outcome. */
const MAX_BUTTONS = 11;

/** Whether `mark` is one `outcome` may have, as far as its range tells. */
function isWithin(mark: number, { minimum, maximum }: OutcomeToMark): boolean {
  return mark >= (minimum ?? -Infinity) && mark <= (maximum ?? Infinity);
}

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
 * The mark of `outcome` after the key `key`, when `typed` was given before,
 * or `undefined` for a key that types none. A digit goes after those typed
 * as long as the mark stays in the range, and starts another otherwise, so
 * that 3 and then 5 are 5 of 5, and 1 and then 5 are 15 of 20.
 */
export function afterKey(
  outcome: OutcomeToMark,
  typed: string,
  key: string,
): string | undefined {
  if (key === "Backspace") {
    return typed.slice(0, -1);
  }
  if (/^\d$/.test(key)) {
    const longer = `${typed}${key}`;
    return /^-?0?$/.test(typed) ||
      (!typed.includes(".") && !isWithin(Number(longer), outcome))
      ? `${typed === "-" ? "-" : ""}${key}`
      : longer;
  }
  if (key === "-") {
    return isWithin(-1, outcome) ? "-" : undefined;
  }
  return (key === "." || key === ",") &&
    outcome.base_type === "float" &&
    !typed.includes(".")
    ? `${typed === "" ? "0" : typed}.`
    : undefined;
}
