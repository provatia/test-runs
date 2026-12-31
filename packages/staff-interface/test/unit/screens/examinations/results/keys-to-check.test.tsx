import type {
  ExaminationInFull,
  ReleaseCounts,
  Scope,
} from "@provatia/platform-client";
import { expect, test } from "vitest";

import { ENGLISH } from "../../../../../src/locales/examinations/english.ts";
import { INDONESIAN } from "../../../../../src/locales/examinations/indonesian.ts";
import { ExaminationResults } from "../../../../../src/screens/examinations/results/examination-results.tsx";
import { NO_RESULT } from "../../../../release-counts.ts";
import {
  answerRequests,
  buttonOf,
  drawn,
  press,
  settle,
  showScreen,
} from "../../../../support.tsx";

const WORDS = ENGLISH.results;

/**
 * A question with a wrong key, as whoever reads no content is told of it
 * before the close.
 */
const UNREAD: ReleaseCounts["keys_to_check"][number] = {
  number: 2,
  opened: 812,
  right: 31,
  key_doubted: true,
  corrected: false,
};

/** The question, whose key names B, where most of 812 candidates chose C. */
const WRONG_KEY: ReleaseCounts["keys_to_check"][number] = {
  ...UNREAD,
  question: {
    item: "itm_2",
    version: 1,
    title: "Public policy cycle",
    key: { label: "B", chosen: 31 },
    most_chosen_wrong: { label: "C", chosen: 640 },
  },
};

/**
 * The results of 812 candidates, with `keysToCheck` among their questions, and
 * what else `counts` say, of which `inDoubt` have their keys in doubt, of an
 * examination that differs from the usual one in `members`.
 */
async function resultsWith(
  keysToCheck: ReleaseCounts["keys_to_check"],
  scopes: readonly Scope[] = ["results:read", "content:read"],
  counts: Partial<ReleaseCounts> = {},
  inDoubt = 0,
  members: Partial<ExaminationInFull> = {},
): Promise<HTMLElement> {
  const release: ReleaseCounts = {
    ...NO_RESULT,
    releasable: 812,
    releasable_entries: Array.from({ length: 812 }, (_, at) => `ent_${at}`),
    results: 812,
    keys_to_check: keysToCheck,
    ...counts,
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
            keys_in_doubt: inDoubt,
            replacements: [],
            ...members,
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
  const list = host.querySelector(
    `ul[aria-label="${WORDS.keysToCheck.title}"]`,
  );
  return [...(list?.children ?? [])].map((row) =>
    ["title", "note", "value"].map(
      (part) => row.querySelector(`.provatia-row-${part}`)?.textContent,
    ),
  );
}

/** platform/staff-interface/results#Wrong key found before the release */
test("the questions whose keys are to be checked stand above the results and lead to the question", async () => {
  const host = await resultsWith([
    WRONG_KEY,
    {
      opened: 812,
      right: 146,
      key_doubted: false,
      corrected: false,
      question: {
        item: "itm_57",
        version: 1,
        title: "Costs and benefits",
        key: { text: "The greater benefit", chosen: 146 },
        most_chosen_wrong: { label: "3", chosen: 1260 },
      },
    },
    {
      number: 88,
      opened: 200,
      right: 44,
      key_doubted: false,
      corrected: false,
      question: { item: "itm_88", version: 1, title: "Local rules" },
    },
  ]);

  expect(rowsOf(host)).toEqual([
    [
      "Question 2: Public policy cycle",
      "Perhaps the key is wrong 31 chose the key, B. 640 chose C.",
      "4% right",
    ],
    [
      "Costs and benefits",
      "146 chose the key, “The greater benefit”. 1,260 chose “3”.",
      "18% right",
    ],
    ["Question 88: Local rules", undefined, "22% right"],
  ]);
  expect(
    [...host.querySelectorAll("h2")].map(({ textContent }) => textContent),
  ).toEqual([WORDS.keysToCheck.title, "812 results"]);
  const link = host.querySelector("ul a");
  expect(link?.getAttribute("href")).toMatch(/\/item-bank\/itm_2$/);
});

/** platform/staff-interface/results#What a wrong key asks of its reader */
test.each<[string, readonly Scope[], string]>([
  [
    "an administrator",
    ["results:read", "results:write", "content:read"],
    "If it is wrong, correct the question, then rescore.",
  ],
  [
    "the role Results",
    ["results:read"],
    "If it is wrong, ask an administrator to correct the question and rescore.",
  ],
])(
  "%s reads what a key is, and what to do about a wrong one",
  async (_, scopes, asked) => {
    const host = await resultsWith([WRONG_KEY], scopes);
    expect(host.querySelector("h2 + p")?.textContent).toBe(
      `Before you release the results, check the key of each of these questions: the answer that is scored as right. ${asked} ${WORDS.keysToCheck.everyQuestion}`,
    );
  },
);

/** platform/staff-interface/results#Key in doubt after the release */
test("a key in doubt is to be checked also once every result is released", async () => {
  for (const [left, said] of [
    [0, WORDS.keysToCheck.checkReleased],
    [1, WORDS.keysToCheck.check],
  ] as const) {
    const host = await resultsWith([WRONG_KEY], undefined, {
      releasable: 0,
      releasable_entries: [],
      not_final: left,
      released: 812 - left,
    });
    expect(host.querySelector("h2 + p")?.textContent).toContain(said);
  }
});

/** platform/staff-interface/results#Right option nobody chose */
test("a right option nobody chose is said so, in either language", async () => {
  const host = await resultsWith([
    {
      number: 2,
      opened: 40,
      right: 0,
      key_doubted: true,
      corrected: false,
      question: {
        item: "itm_2",
        version: 1,
        title: "Public policy cycle",
        key: { label: "B", chosen: 0 },
        most_chosen_wrong: { label: "C", chosen: 28 },
      },
    },
  ]);
  expect(rowsOf(host)).toEqual([
    [
      "Question 2: Public policy cycle",
      "Perhaps the key is wrong Nobody chose the key, B. 28 chose C.",
      "0% right",
    ],
  ]);
  const { choseKey, chose } = INDONESIAN.results.keysToCheck;
  expect([choseKey(0, "B"), choseKey(31, "B"), chose(640, "C")]).toEqual([
    "Tidak ada yang memilih kuncinya, B.",
    "31 orang memilih kuncinya, B.",
    "640 memilih C.",
  ]);
});

/** platform/staff-interface/results#Staff who read no question */
test("staff who read no content see what the platform tells them of a question, which leads nowhere", async () => {
  for (const [told, row] of [
    [UNREAD, ["Question 2", "Perhaps the key is wrong ", "4% right"]],
    [
      WRONG_KEY,
      [
        "Question 2: Public policy cycle",
        "Perhaps the key is wrong 31 chose the key, B. 640 chose C.",
        "4% right",
      ],
    ],
  ] as const) {
    const host = await resultsWith([told], ["results:read"], {}, 1);
    expect(rowsOf(host)).toEqual([row]);
    expect(host.querySelector("ul a")).toBeNull();
    expect(host.textContent).not.toContain(WORDS.keysToCheck.untold);
    expect(host.textContent.includes(WORDS.keysToCheck.askToCheck)).toBe(
      told === UNREAD,
    );
  }
});

/** platform/staff-interface/results#Key in doubt of a shuffled test */
test("staff who read no content learn how many keys are in doubt of questions without a number", async () => {
  const said = "The key of 1 question may be wrong. Whoever may read";
  for (const toCheck of [[], [UNREAD]]) {
    const inDoubt = toCheck.length + 1;
    const host = await resultsWith(toCheck, ["results:read"], {}, inDoubt);
    expect(host.textContent).toContain(said);
  }
  const every = await resultsWith([UNREAD], ["results:read"], {}, 1);
  expect(every.textContent).not.toContain(said);
});

/** platform/staff-interface/results#Answer key of another paper */
test("the page says that the whole key may be another paper's, whether it names a question or none", async () => {
  for (const toCheck of [[], [WRONG_KEY]]) {
    const wrong = { wrong_options_lead: true };
    const host = await resultsWith(toCheck, undefined, wrong);
    expect(host.textContent).toContain(WORDS.keysToCheck.ofAnother);
  }
  const host = await resultsWith([WRONG_KEY]);
  expect(host.textContent).not.toContain(WORDS.keysToCheck.ofAnother);
});

/** platform/staff-interface/results#Key corrected and not rescored */
test("a question corrected since leads to the rescoring, and its key is not said to be right", async () => {
  const host = await resultsWith(
    [{ ...WRONG_KEY, corrected: true }],
    ["results:read", "results:write", "content:read"],
  );
  expect(rowsOf(host)[0]?.[1]).toBe(
    "Perhaps the key is wrong 31 chose the key, B. 640 chose C. This question was corrected.",
  );
  const { ofExamination } = ENGLISH.examinations;
  const ways = [...host.querySelectorAll("li .provatia-button")];
  expect(ways.map((way) => [way.ariaLabel, way.getAttribute("href")])).toEqual([
    [
      ofExamination(WORDS.rescore, "Public policy cycle"),
      "/examinations/exm_1/results/rescoring",
    ],
  ]);
});

/** platform/staff-interface/results#Key found right */
test("staff say that a key in doubt is right, and the question goes", async () => {
  const sent: unknown[] = [];
  const asked = answerRequests((path, body) => {
    if (path.endsWith("/key-confirmation")) {
      const key: unknown = JSON.parse(String(body));
      sent.push(key);
      return key;
    }
    return path.endsWith("/results")
      ? { data: [] }
      : path.endsWith("/release")
        ? {
            ...NO_RESULT,
            released: 812,
            results: 812,
            keys_to_check: sent.length === 0 ? [WRONG_KEY] : [],
          }
        : {
            id: "exm_1",
            title: "Tryout SKB 3",
            state: "published",
            results_released: "at_completion",
            replacements: [],
          };
  });
  const { host } = showScreen(
    <ExaminationResults
      id="exm_1"
      scopes={["results:read", "results:write", "content:read"]}
    />,
  );
  await expect
    .poll(() => host.textContent)
    .toContain(`${WORDS.keysToCheck.checkAtOnce} ${WORDS.keysToCheck.ifWrong}`);

  const label = ENGLISH.examinations.ofExamination(
    WORDS.keysToCheck.isRight,
    "Public policy cycle",
  );
  press(buttonOf(host, label));
  await drawn();
  settle();
  const dialog = document.querySelector("dialog") ?? host;
  expect(dialog.textContent).toContain(
    WORDS.keysToCheck.confirmTitle("Question 2: Public policy cycle"),
  );
  expect(sent).toEqual([]);
  press(buttonOf(dialog, WORDS.keysToCheck.isRight));

  await expect
    .poll(() => host.textContent)
    .not.toContain(WORDS.keysToCheck.title);
  expect(sent).toEqual([{ item: "itm_2", version: 1 }]);
  expect(asked().filter((path) => path.endsWith("/release"))).toHaveLength(2);
});

/** platform/staff-interface/results#Key in doubt where candidates may cancel a result */
test("a key is to be checked at once while candidates may cancel a result, and then before the release", async () => {
  const { check, checkAtOnce } = WORDS.keysToCheck;
  for (const [state, said, unsaid] of [
    ["published", checkAtOnce, check],
    ["closed", check, checkAtOnce],
  ] as const) {
    const host = await resultsWith([WRONG_KEY], undefined, {}, 1, {
      state,
      results_released: "by_staff",
      candidates_may_cancel: true,
    });
    expect(host.textContent).toContain(said);
    expect(host.textContent).not.toContain(unsaid);
  }
});

/** platform/staff-interface/results#Questions that were not checked */
test("the questions that were not checked are counted, with the reason", async () => {
  const unchecked: ReleaseCounts["keys_unchecked"] = [
    { reason: "few_candidates", questions: 1 },
    { reason: "scored_elsewhere", questions: 2 },
    { reason: "no_greatest_score", questions: 3 },
    { reason: "every_option_scores", questions: 45 },
    { reason: "several_questions", questions: 10 },
  ];
  const beside = await resultsWith([WRONG_KEY], undefined, {
    keys_unchecked: unchecked,
  });
  expect(beside.querySelector("section")?.textContent).toContain(
    "Keys not checked: 1 question with fewer than 30 scored answers, 2 questions scored by a person or another program, 3 questions without a greatest number of points, 45 questions of which every option gives points, and 10 questions scored together, as the gaps of one text are.",
  );

  const [few] = unchecked;
  const alone = await resultsWith([], undefined, {
    keys_unchecked: few ? [few] : [],
  });
  expect(alone.querySelectorAll("h2")).toHaveLength(0);
  expect(alone.textContent).toContain(
    "Keys not checked: 1 question with fewer than 30 scored answers.",
  );
});

/** platform/staff-interface/results#Nothing to check */
test("without a question to check the results begin with their list", async () => {
  const host = await resultsWith([]);
  expect(host.querySelectorAll("h2")).toHaveLength(0);
  expect(host.textContent).not.toContain(WORDS.keysToCheck.check);
});
