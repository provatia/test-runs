import type { ReleaseCounts, Scope } from "@provatia/platform-client";
import { expect, test } from "vitest";

import { ENGLISH } from "../../../../../src/locales/examinations/english.ts";
import { INDONESIAN } from "../../../../../src/locales/examinations/indonesian.ts";
import { ExaminationResults } from "../../../../../src/screens/examinations/results/examination-results.tsx";
import { answerRequests, showScreen } from "../../../../support.tsx";

const WORDS = ENGLISH.results;

/** A question whose key names B, where most of 812 candidates chose C. */
const WRONG_KEY: ReleaseCounts["least_right"][number] = {
  number: 2,
  opened: 812,
  right: 31,
  question: {
    item: "itm_2",
    title: "Public policy cycle",
    key: { label: "B", chosen: 31 },
    most_chosen_wrong: { label: "C", chosen: 640 },
  },
};

/** The results of 812 candidates, with `leastRight` among their questions. */
async function resultsWith(
  leastRight: ReleaseCounts["least_right"],
  scopes: readonly Scope[] = ["results:read", "content:read"],
): Promise<HTMLElement> {
  const release: ReleaseCounts = {
    releasable: 812,
    releasable_entries: Array.from({ length: 812 }, (_, at) => `ent_${at}`),
    releasable_with_incidents: [],
    not_final: 0,
    released: 0,
    results: 812,
    not_rescored: 0,
    least_right: leastRight,
  };
  answerRequests((path) =>
    path.endsWith("/results")
      ? { data: [] }
      : path.endsWith("/release")
        ? release
        : {
            id: "exm_1",
            title: "Tryout SKB 3",
            state: "closed",
            replacements: [],
          },
  );
  const { host } = showScreen(
    <ExaminationResults id="exm_1" scopes={scopes} />,
  );
  await expect.poll(() => host.textContent).toContain(WORDS.noResults);
  return host;
}

/** The rows of the questions, each as its title, its note, and its share. */
function rowsOf(host: HTMLElement): (string | null | undefined)[][] {
  const list = host.querySelector(`ul[aria-label="${WORDS.leastRight.title}"]`);
  return [...(list?.children ?? [])].map((row) =>
    ["title", "note", "value"].map(
      (part) => row.querySelector(`.provatia-row-${part}`)?.textContent,
    ),
  );
}

/** platform/staff-interface/results#Wrong key found before the release */
test("the questions answered right least often stand above the results and lead to the question", async () => {
  const host = await resultsWith([
    WRONG_KEY,
    {
      opened: 812,
      right: 146,
      question: {
        item: "itm_57",
        title: "Costs and benefits",
        key: { text: "The greater benefit", chosen: 146 },
        most_chosen_wrong: { label: "3", chosen: 1260 },
      },
    },
    {
      number: 88,
      opened: 200,
      right: 44,
      question: { item: "itm_88", title: "Local rules" },
    },
  ]);

  expect(rowsOf(host)).toEqual([
    [
      "Question 2: Public policy cycle",
      "31 chose the right answer, B. 640 chose C.",
      "4% right",
    ],
    [
      "Costs and benefits",
      "146 chose the right answer, “The greater benefit”. 1,260 chose “3”.",
      "18% right",
    ],
    ["Question 88: Local rules", undefined, "22% right"],
  ]);
  expect(
    [...host.querySelectorAll("h2")].map(({ textContent }) => textContent),
  ).toEqual([WORDS.leastRight.title, "812 results"]);
  const link = host.querySelector("ul a");
  expect(link?.getAttribute("href")).toMatch(/\/item-bank\/itm_2$/);
  expect(host.textContent).toContain(WORDS.leastRight.check);
});

/** platform/staff-interface/results#Right option nobody chose */
test("a right option nobody chose is said so, in either language", async () => {
  const host = await resultsWith([
    {
      number: 2,
      opened: 40,
      right: 0,
      question: {
        item: "itm_2",
        title: "Public policy cycle",
        key: { label: "B", chosen: 0 },
        most_chosen_wrong: { label: "C", chosen: 28 },
      },
    },
  ]);
  expect(rowsOf(host)).toEqual([
    [
      "Question 2: Public policy cycle",
      "Nobody chose the right answer, B. 28 chose C.",
      "0% right",
    ],
  ]);
  const { choseKey, chose } = INDONESIAN.results.leastRight;
  expect([choseKey(0, "B"), choseKey(31, "B"), chose(640, "C")]).toEqual([
    "Tidak ada yang memilih kuncinya, B.",
    "31 orang memilih kuncinya, B.",
    "640 memilih C.",
  ]);
});

/** platform/staff-interface/results#Staff who read no question */
test("staff who read no content see the number and the share alone", async () => {
  const { number, opened, right } = WRONG_KEY;
  const counted = number === undefined ? [] : [{ number, opened, right }];
  const host = await resultsWith(counted, ["results:read"]);
  expect(rowsOf(host)).toEqual([["Question 2", undefined, "4% right"]]);
  expect(host.querySelector("ul a")).toBeNull();
});

/** platform/staff-interface/results#Nothing to check */
test("without a question to check the results begin with their list", async () => {
  const host = await resultsWith([]);
  expect(host.querySelectorAll("h2")).toHaveLength(0);
  expect(host.textContent).not.toContain(WORDS.leastRight.check);
});
