/** Finding a test template, and reading what it holds. */
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { ENGLISH as WORDS } from "../../../../../src/locales/new-test/english.ts";
import { Template } from "../../../../../src/screens/item-bank/new-test/template.tsx";
import { Templates } from "../../../../../src/screens/item-bank/new-test/templates.tsx";
import { answerRequests, showScreen } from "../../../../support.tsx";
import {
  CIVIL_SERVICE,
  ENGLISH_FOR_GUIDES,
  TEST_TEMPLATES,
} from "../../../../test-templates.ts";

const { templates: words, template: templateWords } = WORDS;

/** The text of each element of `host` that `selector` finds. */
function textsOf(host: HTMLElement, selector: string): readonly string[] {
  return [...host.querySelectorAll(selector)].map(
    ({ textContent }) => textContent,
  );
}

/** What each row of `host` says: its title, its note, and its value. */
function rowsOf(host: HTMLElement): readonly (readonly string[])[] {
  return [...host.querySelectorAll(".provatia-row")].map((row) =>
    ["title", "note", "value"].map(
      (part) => row.querySelector(`.provatia-row-${part}`)?.textContent ?? "",
    ),
  );
}

/** platform/staff-interface/tests#Template found by a word */
test("the templates stand under what they are for, and a word of either language finds those that have it", async () => {
  const requests = answerRequests(() => TEST_TEMPLATES);
  const { host } = showScreen(<Templates />);
  await expect
    .poll(() => textsOf(host, "h2"))
    .toEqual([
      words.groups.civil_service,
      words.groups.school_subject,
      words.groups.english,
      words.groups.japanese_and_korean,
    ]);
  const enter = async (sought: string) => {
    await userEvent.fill(host.querySelector("input") ?? host, sought);
  };
  await enter("Korea");
  await expect
    .poll(() => textsOf(host, ".provatia-row-title"))
    .toEqual(["Upper secondary school: Korean", "Korean for working in Korea"]);
  expect(textsOf(host, "[role=status]")).toEqual([words.found(2)]);
  // Of the name in Indonesian, and of the words it is found by besides.
  await enter("kompetensi PNS");
  await expect
    .poll(() => textsOf(host, ".provatia-row-title"))
    .toEqual([CIVIL_SERVICE.name.en]);
  expect(requests()).toEqual(["/v1/test-templates"]);
});

/** platform/staff-interface/tests#Template sought by the name of a test */
test("a search that finds no template says what they are named by, and shows them all", async () => {
  answerRequests(() => TEST_TEMPLATES);
  const { host } = showScreen(<Templates />);
  await expect.poll(() => textsOf(host, "h2")).toHaveLength(4);
  const all = textsOf(host, ".provatia-row-title");

  await userEvent.fill(host.querySelector("input") ?? host, "utbk");

  await expect
    .poll(() => textsOf(host, "[role=status]"))
    .toEqual([words.noneFound]);
  expect(textsOf(host, "h2")).toHaveLength(4);
  expect(textsOf(host, ".provatia-row-title")).toEqual(all);
  expect(host.querySelector("details")?.open).toBe(false);
});

/** platform/staff-interface/tests#Template found by a word */
test("a template shows its parts, their times and points, and which scores are estimates", async () => {
  answerRequests(() => ENGLISH_FOR_GUIDES);
  const { host } = showScreen(<Template id={ENGLISH_FOR_GUIDES.id} />);
  await expect
    .poll(() => textsOf(host, "h1"))
    .toEqual([ENGLISH_FOR_GUIDES.name.en]);
  expect(textsOf(host, "dd")).toEqual([
    templateWords.timeInParts(3),
    `Overall, Listening${templateWords.whyEstimated}`,
  ]);
  expect(textsOf(host, "h3")).toEqual([
    "Part 1: Listening",
    templateWords.partsHeading(2, 3),
  ]);
  expect(textsOf(host, "h3 + .staff-lead")).toEqual(["30 minutes"]);
  expect(rowsOf(host)).toEqual([
    ["Listening, Part 1", "10 questions \u00b7 Typed answer", "0 of 10 points"],
    ["Listening, Part 2", "10 questions \u00b7 Typed answer", "0 of 10 points"],
    [
      "Part 2: Reading",
      "40 questions \u00b7 Multiple choice, typed answer \u00b7 60 minutes \u00b7 a wrong answer costs 0.25 points",
      "0 of 40 points",
    ],
    [
      "Part 3: Writing",
      "2 questions \u00b7 Essay \u00b7 60 minutes",
      "0 of 27 points",
    ],
  ]);
});

test("a template of one part shows the time of that part, and no heading of it", async () => {
  answerRequests(() => CIVIL_SERVICE);
  const { host } = showScreen(<Template id={CIVIL_SERVICE.id} />);
  await expect.poll(() => textsOf(host, "dd")).toEqual(["100 minutes"]);
  expect(textsOf(host, "h3")).toEqual([]);
  expect(rowsOf(host).map(([title]) => title)).toEqual([
    "Tes Wawasan Kebangsaan",
    "Tes Intelegensia Umum",
    "Tes Karakteristik Pribadi",
  ]);
});
