/** What a list shows before its items. */
import { LETTERED, NUMBERED } from "../reading/options.ts";

/** The kinds of lists that count, by the names that styles have for them. */
const COUNTING: Readonly<Record<string, string | undefined>> = {
  ...{ 1: "1", A: "A", a: "a", I: "I", i: "i", decimal: "1" },
  ...{ "upper-alpha": "A", "upper-latin": "A", "upper-roman": "I" },
  ...{ "lower-alpha": "a", "lower-latin": "a", "lower-roman": "i" },
};

/** The numerals that a Roman number is made of, the greatest first. */
const NUMERALS = [
  [10, "X"],
  [9, "IX"],
  [5, "V"],
  [4, "IV"],
  [1, "I"],
] as const;

/** `number` in Roman numerals. */
function romanOf(number: number): string {
  const [value, sign] = NUMERALS.find(([each]) => each <= number) ?? [];
  return value === undefined ? "" : `${sign}${romanOf(number - value)}`;
}

/**
 * What `list` shows before `item`, its `number`-th: a number or a letter, and
 * nothing for a bullet.
 */
export function headOf(
  item: HTMLLIElement,
  list: HTMLElement,
  number: number,
): string {
  const [{ style: own }, { style: shared }] = [item, list];
  const kind =
    COUNTING[
      own.listStyleType ||
        (item.getAttribute("type") ?? "") ||
        shared.listStyleType ||
        (list instanceof HTMLOListElement ? list.type || "1" : "")
    ];
  if (kind === undefined) {
    return "";
  }
  const count =
    kind === "1"
      ? String(number)
      : /a/i.test(kind)
        ? String.fromCharCode(64 + number)
        : romanOf(number);
  return `${/[ai]/.test(kind) ? count.toLowerCase() : count}. `;
}

/** Where `line` begins behind its number, or the letter of its option. */
export function behindHead(line: string): number {
  return (NUMBERED.exec(line) ?? LETTERED.exec(line))?.[0].length ?? 0;
}
