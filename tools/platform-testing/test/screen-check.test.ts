import type { Page } from "@playwright/test";
import { expect, test } from "vitest";

import { stringsOutsideLocale } from "../src/screen-check.ts";

/** The numbers of a question, or of the questions of an item. */
interface Numbers {
  readonly first: number;
  readonly last: number;
}

/** Strings of a locale, as those of the player are. */
const STRINGS = {
  title: "Your answers",
  score: (score: number, maximum: number | undefined) =>
    maximum === undefined
      ? `${score.toLocaleString("en")} points`
      : `${score.toLocaleString("en")} of ${maximum.toLocaleString("en")} points`,
  question: ({ first, last }: Numbers) =>
    first === last
      ? `Question ${String(first)}`
      : `Questions ${String(first)} to ${String(last)}`,
  numbers: ({ first, last }: Numbers) => `${String(first)} to ${String(last)}`,
  closed: (numbers?: Numbers) =>
    numbers === undefined
      ? "An earlier question closed"
      : `Question ${String(numbers.first)} closed`,
};

/** Those of `shown` that a page showing them shows outside `STRINGS`. */
function outside(shown: readonly string[]): Promise<string[]> {
  const page = { evaluate: () => Promise.resolve(shown) };
  return stringsOutsideLocale(page as unknown as Page, STRINGS);
}

test("what a function of the locale gives of data, of the numbers of a question, and of nothing is the locale's", async () => {
  expect(
    await outside([
      "Your answers",
      "7 points",
      "7 of 10 points",
      "Question 1",
      "Questions 2 to 11",
      "An earlier question closed",
      "Question 12 closed",
    ]),
  ).toEqual([]);
});

test("a dot that parts a text from the one before it is no word", async () => {
  const words = ["\u00b7 Jawaban Anda"];
  expect(await outside(["\u00b7", "\u00b7 Your answers", ...words])).toEqual(
    words,
  );
});

test("a word the locale does not hold is outside it, beside a number or not", async () => {
  const words = ["Soal 1", "Questions 2 until 11", "Back to the results"];
  expect(await outside(["Question 1", ...words])).toEqual(words);
});
