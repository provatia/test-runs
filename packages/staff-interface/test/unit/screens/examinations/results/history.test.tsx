/** How a result came about: who made it what it is, and what each changed. */
import type {
  CohortScale,
  MarksOfResponse,
  ResultOfOneAttempt,
  Scope,
} from "@provatia/platform-client";
import { expect, test } from "vitest";

import { sentenceCase } from "../../../../../src/language/sentence-case.ts";
import { ENGLISH as COMMON } from "../../../../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../../../../src/locales/examinations/english.ts";
import { AttemptResult } from "../../../../../src/screens/examinations/results/attempt-result.tsx";
import { shownMoment } from "../../../../../src/time/shown.ts";
import { answerRequests, showScreen } from "../../../../support.tsx";

const WORDS = EXAMINATIONS.results;

/** The scopes of the role "Results". */
const RESULTS: readonly Scope[] = [
  "examinations:read",
  "marks:read",
  "results:read",
  "results:release",
];

/** The JSON binding of the float `value`. */
function float(value: number) {
  return { base: { float: value } };
}

/** A released result, of `items`, whose revisions are `revisions`. */
function resultWith(
  revisions: ResultOfOneAttempt["revisions"],
  items: ResultOfOneAttempt["items"],
  terminations: ResultOfOneAttempt["terminations"] = [],
): ResultOfOneAttempt {
  return {
    attempt: "att_1",
    examination: "exm_1",
    examination_title: "Tryout SKB",
    test_title: "SKB Analis Kebijakan",
    test_version: 2,
    entry: "ent_1",
    name: "Rina Wijaya",
    reference: "P021",
    attempts: [{ attempt: "att_1", number: 1, ranked: false }],
    completed_at: "2027-01-16T02:42:00Z",
    released_at: "2027-01-18T03:00:00Z",
    released_by: "stf_eko",
    terminated: false,
    withdrawn: false,
    withdrawals: [],
    terminations,
    status: "final",
    cancellable: false,
    candidate_outcomes: [],
    outcomes: [],
    sections_cut_short: [],
    engine_outcomes: [],
    revisions,
    items,
  };
}

/**
 * The rows of the history of a result with `revisions`, of `items`, as the role
 * "Results" reads it.
 */
async function historyOf(
  revisions: ResultOfOneAttempt["revisions"],
  items: ResultOfOneAttempt["items"] = [],
  scales: readonly CohortScale[] = [],
  terminations: ResultOfOneAttempt["terminations"] = [],
): Promise<readonly (string | undefined)[]> {
  answerRequests((path) =>
    path.startsWith("/v1/attempts/")
      ? resultWith(revisions, items, terminations)
      : {
          id: "exm_1",
          title: "Tryout SKB",
          state: "closed",
          cohort_scoring: { computing: false, scales },
          data: [],
        },
  );
  const { host } = showScreen(
    <AttemptResult examination="exm_1" id="att_1" scopes={RESULTS} />,
  );
  const rows = () => [
    ...host.querySelectorAll(`[aria-label="${WORDS.history}"] > li`),
  ];
  await expect.poll(rows).not.toHaveLength(0);
  return rows().map((row) => row.textContent);
}

const COMPLETION = {
  number: 1,
  kind: "completion",
  revised_at: "2027-01-16T02:42:00Z",
  given: [],
  changed: [],
  annulled: [],
  rescorings: [],
} as const;

/**
 * platform/staff-interface/results#Score changed after the release
 * platform/staff-interface/results#Score entered before the attempt
 */
test("a score from elsewhere stands in the history as it was given and as it was changed, with who, why, and what it made of the final score", async () => {
  const skd = { identifier: "SKD", label: "SKD score" };
  const final = { identifier: "FINAL", label: "Final score" };

  const rows = await historyOf([
    COMPLETION,
    {
      number: 2,
      kind: "outcome_given",
      revised_at: "2027-01-16T02:42:01Z",
      given_by: "stf_citra",
      given: [{ ...skd, after: float(350) }],
      changed: [{ ...final, after: float(28.4545) }],
      annulled: [],
      rescorings: [],
    },
    {
      number: 3,
      kind: "outcome_given",
      revised_at: "2027-01-18T07:20:00Z",
      given_by: "stf_citra",
      reason: "Typed wrong: the announcement says 450",
      given: [{ ...skd, before: float(350), after: float(450) }],
      changed: [{ ...final, before: float(28.4545), after: float(35.7273) }],
      annulled: [],
      rescorings: [],
    },
  ]);

  expect(rows).toHaveLength(4);
  expect(rows[0]).toContain("SKD score changed from 350 to 450");
  expect(rows[0]).toContain("Final score: from 28.455 to 35.727");
  expect(rows[0]).toContain("Typed wrong: the announcement says 450");
  expect(rows[1]).toContain(WORDS.wasReleased);
  expect(rows[2]).toContain("SKD score came in: 350");
  expect(rows[2]).toContain(`Entered by: ${COMMON.actors.colleague}`);
  expect(rows[2]).toContain("Final score: 28.455");
  expect(rows[3]).toContain(WORDS.revisions.completion);
  expect(rows[3]).toContain("With the test SKB Analis Kebijakan, version 2");
});

/**
 * platform/staff-interface/results#Scores over all candidates computed again
 * platform/staff-interface/results#New scale without the withdrawn candidates
 * platform/staff-interface/results#New scale after a rescoring that changed no points
 */
test("cohort scores computed again stand in the history with what they were", async () => {
  const cohort = { identifier: "PU_STD", label: "Penalaran Umum" };

  const rows = await historyOf(
    [
      COMPLETION,
      {
        number: 2,
        kind: "cohort_scores",
        revised_at: "2027-01-17T02:05:00Z",
        given: [{ ...cohort, after: float(541.29) }],
        changed: [],
        annulled: [],
        rescorings: [],
      },
      {
        number: 3,
        kind: "cohort_scores",
        revised_at: "2027-01-19T02:05:00Z",
        given: [{ ...cohort, before: float(541.29), after: float(548.02) }],
        changed: [],
        annulled: [],
        rescorings: [],
      },
    ],
    [],
    [
      {
        computed_at: "2027-01-17T02:05:01Z",
        compared: [
          {
            target: "PU_STD",
            candidates: 61,
            source_mean: 6.45,
            source_standard_deviation: 2.58,
          },
        ],
      },
      {
        computed_at: "2027-01-19T02:05:01Z",
        asked_by: "stf_citra",
        reason: "Two candidates were withdrawn",
        compared: [
          {
            target: "PU_STD",
            candidates: 59,
            source_mean: 6.39,
            source_standard_deviation: 2.6,
          },
        ],
      },
    ],
  );

  expect(rows).toHaveLength(5);
  expect(rows[3]).toContain(WORDS.revisions.cohort_scores);
  expect(rows[1]).toContain(WORDS.revisions.cohort_scores);
  expect(rows[1]).toContain("Penalaran Umum changed from 541.29 to 548.02");
  for (const said of [
    WORDS.cohort.newScale,
    WORDS.cohort.countsSince,
    COMMON.actors.colleague,
    "Two candidates were withdrawn",
    "PU_STD: from the mean 6.45 and the standard deviation 2.58 over 61 candidates to the mean 6.39 and the standard deviation 2.6 over 59 candidates",
  ]) {
    expect(rows[0]).toContain(said);
  }
});

/** What put version 2 of the question `item` in place of version 1. */
function rescoringOf(item: string, asked_at: string, reason: string) {
  const version = { id: item, kind: "item", title: item } as const;
  return {
    asked_by: "stf_citra",
    asked_at,
    reason,
    versions: [{ ...version, version: 2, replaced_version: 1 }],
    pass_marks: [],
  };
}

/** A revision that `made` made at once, by which the total fell by 1. */
function fallenBy(
  made: Partial<ResultOfOneAttempt["revisions"][number]>,
): ResultOfOneAttempt["revisions"] {
  const total = { identifier: "SCORE", before: float(4), after: float(3) };
  const revised_at = "2027-01-19T02:05:09Z";
  const rescored = { kind: "rescored", number: 2, revised_at } as const;
  return [
    COMPLETION,
    { ...COMPLETION, ...rescored, changed: [total], ...made },
  ];
}

/** The text of each cause in the row `row` of the history, and of the rest. */
function told(row: Element | undefined) {
  const causes = [...(row?.querySelectorAll("li") ?? [])];
  const rest = [...(row?.querySelectorAll("p") ?? [])];
  return {
    causes: causes.map((cause) => cause.textContent),
    rest: rest
      .filter((said) => said.closest("li") === row)
      .map((said) => said.textContent),
  };
}

/** The first row of the history as it is drawn. */
const firstRow = () =>
  document.querySelector(`[aria-label="${WORDS.history}"] > li`) ?? undefined;

/** platform/staff-interface/results#Two keys corrected at once */
test("two rescorings that reached a result at once stand under one entry, with what became of the total once, under neither", async () => {
  const rows = await historyOf(
    fallenBy({
      rescorings: [
        rescoringOf("itm_1", "2027-01-19T02:05:00Z", "B is right"),
        rescoringOf("itm_2", "2027-01-19T02:05:06Z", "C is right"),
      ],
    }),
  );

  expect(rows).toHaveLength(3);
  expect(rows[0]).toContain(WORDS.atOnce);
  const { causes, rest } = told(firstRow());
  expect(causes).toHaveLength(2);
  const expected = [
    ["C is right", "itm_2"],
    ["B is right", "itm_1"],
  ];
  for (const [place, said] of expected.entries()) {
    for (const part of [
      WORDS.revisions.rescored,
      COMMON.actors.colleague,
      ...said,
    ]) {
      expect(causes[place]).toContain(part);
    }
    expect(causes[place]).not.toContain("Total");
  }
  expect(rest).toEqual([WORDS.changed.together, "Total: from 4 to 3"]);
});

/** platform/staff-interface/results#Annulment and a corrected key at once */
test("an annulment beside a rescoring is not said to have taken a point", async () => {
  await historyOf(
    fallenBy({
      annulled: [
        {
          item: "itm_4",
          annulled_by: "stf_citra",
          annulled_at: "2027-01-19T02:05:00Z",
          reason: "None is right",
        },
      ],
      rescorings: [rescoringOf("itm_2", "2027-01-19T02:05:00Z", "C is right")],
    }),
  );

  const { causes, rest } = told(firstRow());
  expect(causes).toHaveLength(2);
  expect(causes[0]).toContain("itm_4: everyone got its points");
  expect(causes[0]).toContain("None is right");
  expect(causes[1]).toContain("C is right");
  expect(causes.join(" ")).not.toContain("Total");
  expect(rest).toEqual([WORDS.changed.together, "Total: from 4 to 3"]);
});

/** platform/staff-interface/results#Question annulled and then corrected */
test("an annulled question stands in the history with who, why, and what it made of the score, also once it was corrected", async () => {
  const score = { identifier: "SCORE", label: "Score" };
  const rescored = { ...COMPLETION, kind: "rescored" } as const;
  const rows = await historyOf(
    [
      COMPLETION,
      {
        ...rescored,
        number: 2,
        revised_at: "2027-01-19T02:05:07Z",
        changed: [{ ...score, before: float(70), after: float(75) }],
        annulled: [
          {
            item: "itm_12",
            annulled_by: "stf_citra",
            annulled_at: "2027-01-19T02:05:00Z",
            reason: "B and C are both right",
          },
        ],
      },
      {
        ...rescored,
        number: 3,
        revised_at: "2027-01-20T02:05:00Z",
        changed: [{ ...score, before: float(75), after: float(70) }],
      },
    ],
    [
      {
        key: "I12",
        number: 12,
        item: "itm_12",
        version: 2,
        opened: true,
        annulled: false,
        outcomes: {},
        duration: 40,
      },
    ],
  );

  expect(rows).toHaveLength(4);
  expect(rows[0]).toContain(WORDS.revisions.rescored);
  expect(rows[0]).toContain("Score: from 75 to 70");
  expect(rows[1]).toContain("Question 12: everyone got its points");
  expect(rows[1]).toContain(COMMON.actors.colleague);
  expect(rows[1]).toContain("B and C are both right");
  expect(rows[1]).toContain("Score: from 70 to 75");
  expect(rows[2]).toContain(WORDS.wasReleased);
  expect(rows[3]).toContain(WORDS.revisions.completion);
});

/** platform/staff-interface/results#Question annulled by a system of the organisation */
test("a question annulled by nobody the platform knows stands in the history with the time and the score alone", async () => {
  const rows = await historyOf(fallenBy({ annulled: [{ item: "itm_4" }] }));

  const at = shownMoment("2027-01-19T02:05:09Z", "en");
  expect(rows[0]).toBe(
    `itm_4: everyone got its pointsTotal: from 4 to 3${sentenceCase(at, "en")}`,
  );
});

/** platform/staff-interface/results#Pass mark and a key corrected after the release */
test("a rescoring stands in the history with who had it done and why, which version took the place of which, and the pass mark it moved", async () => {
  const score = { identifier: "SCORE" };
  const pass = { identifier: "PASS" };
  const passed = (value: boolean) => ({ base: { boolean: value } });
  const rescored = { ...COMPLETION, kind: "rescored" } as const;
  const rows = await historyOf(
    [
      COMPLETION,
      {
        ...rescored,
        number: 2,
        revised_at: "2027-01-19T02:05:07Z",
        changed: [{ ...score, before: float(70), after: float(75) }],
        rescorings: [
          {
            asked_by: "stf_citra",
            asked_at: "2027-01-19T02:05:00Z",
            reason: "C is right, and not A",
            versions: [
              {
                id: "itm_5",
                kind: "item",
                title: "Planets",
                version: 2,
                replaced_version: 1,
              },
            ],
            pass_marks: [],
          },
        ],
      },
      {
        ...rescored,
        number: 3,
        revised_at: "2027-01-20T02:05:07Z",
        changed: [{ ...pass, before: passed(true), after: passed(false) }],
        rescorings: [
          {
            asked_by: "stf_citra",
            asked_at: "2027-01-20T02:05:00Z",
            reason: "The decree says 81",
            versions: [
              {
                id: "tst_1",
                kind: "test",
                title: "SKB",
                version: 4,
                replaced_version: 2,
              },
            ],
            pass_marks: [{ ...score, before: 75, after: 81 }],
          },
        ],
      },
    ],
    [
      {
        key: "I5",
        number: 5,
        item: "itm_5",
        version: 2,
        opened: true,
        annulled: false,
        outcomes: {},
        duration: 40,
      },
    ],
  );

  expect(rows).toHaveLength(4);
  const [mark, key] = rows;
  for (const said of [
    WORDS.revisions.rescored,
    COMMON.actors.colleague,
    "The decree says 81",
    "The scoring of the test: version 4 in place of version 2",
    "Pass mark of Total: from 75 to 81",
    "Passed: from Yes to No",
  ]) {
    expect(mark).toContain(said);
  }
  for (const said of [
    WORDS.revisions.rescored,
    COMMON.actors.colleague,
    "C is right, and not A",
    "Question 5 “Planets”: version 2 in place of version 1",
    "Total: from 70 to 75",
  ]) {
    expect(key).toContain(said);
  }
  expect(key).not.toContain("Pass mark");
});

/** A mark and a correction say more than the revisions they made. */
test("a mark and its correction are not said twice", async () => {
  const rows = await historyOf([
    COMPLETION,
    { ...COMPLETION, number: 2, kind: "mark" },
    { ...COMPLETION, number: 3, kind: "correction" },
  ]);

  expect(rows).toHaveLength(2);
});

/** platform/staff-interface/results#Parent who asks who decided */
test("a correction names the mark before it and what it made of the scores, each of several its own", async () => {
  const correctionOf = (
    [number, response]: readonly [number, string],
    [before, after]: readonly [number, number],
    total: readonly [number, number],
  ): ResultOfOneAttempt["revisions"][number] => ({
    ...COMPLETION,
    number,
    kind: "correction",
    response,
    given: [
      { identifier: "SCORE", before: float(before), after: float(after) },
    ],
    changed: [
      { identifier: "SCORE", before: float(total[0]), after: float(total[1]) },
    ],
  });
  const essay = (
    number: number,
    response: string,
    ...values: readonly number[]
  ) => ({
    ...{ key: response, number, outcomes: {} },
    marks: {
      response,
      marks: [],
      corrections: values.map((value, place) => ({
        ...{ id: `cor_${response}_${String(place)}`, response, value },
        ...{ outcome: "SCORE", reason: "Appeal", corrected_by: "stf_dewi" },
        ranges: {},
        corrected_at: `2027-01-17T0${String(number)}:0${String(place)}:00Z`,
      })),
    },
  });

  const rows = await historyOf(
    [
      COMPLETION,
      // The kernel took that of the second question first.
      correctionOf([2, "rsp_2"], [3, 6], [50, 55.41]),
      correctionOf([3, "rsp_1"], [4, 5], [55.41, 57]),
      correctionOf([4, "rsp_1"], [5, 2], [57, 54]),
    ],
    [essay(1, "rsp_1", 5, 7, 2), essay(2, "rsp_2", 6)].map(
      (item) => item as unknown as ResultOfOneAttempt["items"][number],
    ),
  );

  const [, second, third, refused, first] = rows;
  expect(second).toContain("Question 2 corrected from 3 to 6");
  expect(second).toContain("Total: from 50 to 55.41");
  expect(third).toContain("Question 1 corrected from 5 to 2");
  expect(third).toContain("Total: from 57 to 54");
  expect(refused).toContain("Question 1 corrected to 7");
  expect(refused).not.toContain("Total");
  expect(first).toContain("Question 1 corrected from 4 to 5");
  expect(first).toContain("Total: from 55.41 to 57");
});

/** platform/staff-interface/results#Mark its marker changed */
test("a mark that its marker changed says so, and the one in its place does not", async () => {
  const [first, second] = [3, 4].map((score) => ({
    id: `mrk_${String(score)}`,
    marked_by: "stf_ani",
    marked_at: `2027-01-17T02:0${String(score)}:00Z`,
    values: { SCORE: score },
    ranges: {},
  }));
  const marks = {
    marks: [{ ...first, replaced_at: "2027-01-17T02:04:00Z" }, second],
    corrections: [],
  };
  const essay = { key: "ESSAY", number: 1, outcomes: {}, marks };

  const [, counted, replaced] = await historyOf(
    [COMPLETION],
    [essay as unknown as ResultOfOneAttempt["items"][number]],
  );

  expect(counted).toContain("marked 4");
  expect(counted).not.toContain(WORDS.doesNotCount);
  expect(replaced).toContain("marked 3");
  expect(replaced).toContain(WORDS.changedByMarker);
});

/** platform/staff-interface/results#Mark given out of other points */
test("a mark and a correction out of other points say so with both, and those that count do not", async () => {
  const ranges = { SCORE: { minimum: 0, maximum: 4 } };
  const before = { SCORE: { minimum: 0, maximum: 5 } };
  const marks: MarksOfResponse = {
    response: "rsp_1",
    examination: "exm_1",
    state: "settled",
    marks: [
      {
        id: "mrk_1",
        marked_by: "stf_ani",
        marked_at: "2027-01-17T02:00:00Z",
        values: { SCORE: 5 },
        ranges: before,
        other_ranges: ranges,
      },
      {
        id: "mrk_2",
        marked_by: "stf_budi",
        marked_at: "2027-01-17T03:00:00Z",
        values: { SCORE: 3 },
        ranges,
      },
    ],
    corrections: [
      {
        id: "cor_1",
        response: "rsp_1",
        outcome: "SCORE",
        value: 5,
        reason: "Appeal 2027-014 upheld",
        corrected_by: "stf_dewi",
        corrected_at: "2027-01-17T04:00:00Z",
        ranges: before,
        other_ranges: ranges,
      },
    ],
  };
  const essay = { key: "ESSAY", number: 1, outcomes: {}, marks };

  const rows = await historyOf(
    [COMPLETION],
    [essay as unknown as ResultOfOneAttempt["items"][number]],
  );

  const [, corrected, counted, other] = rows;
  const why = WORDS.givenInOtherRange("out of 5 points", "out of 4 points");
  expect(corrected).toContain("corrected to 5 of 5");
  expect(corrected).toContain(why);
  expect(counted).toContain("marked 3 of 4");
  expect(counted).not.toContain(WORDS.doesNotCount);
  expect(other).toContain("marked 5 of 5");
  expect(other).toContain(WORDS.doesNotCount);
  expect(other).toContain(why);
});

/** platform/staff-interface/results#Essay of two criteria */
test("a mark on two criteria names each, and a correction the one that it changes", async () => {
  const essay = {
    key: "ESSAY",
    number: 3,
    outcomes: {},
    marked_labels: { CONTENT: "Content", LANGUAGE: "Language" },
    marks: {
      marks: [
        {
          id: "mrk_1",
          marked_by: "stf_ani",
          marked_at: "2027-01-17T02:00:00Z",
          values: { CONTENT: 3, LANGUAGE: 2 },
          ranges: {
            CONTENT: { minimum: 0, maximum: 5 },
            LANGUAGE: { minimum: 1, maximum: 6 },
          },
        },
      ],
      corrections: [
        {
          id: "cor_1",
          outcome: "LANGUAGE",
          value: 4,
          ranges: { LANGUAGE: { minimum: 1, maximum: 6 } },
          reason: "Appeal 2027-014 upheld",
          corrected_by: "stf_dewi",
          corrected_at: "2027-01-17T04:00:00Z",
        },
      ],
    },
  };

  const [, corrected, marked] = await historyOf(
    [COMPLETION],
    [essay as unknown as ResultOfOneAttempt["items"][number]],
  );

  const two = `${WORDS.scoreOnScale("2", "1", "6")} (Language)`;
  expect(marked).toContain(`Question 3 marked 3 of 5 (Content) + ${two}`);
  expect(corrected).toContain("Question 3: Language corrected to 4");
});

/** platform/staff-interface/results#Attempt ended for misconduct and cleared */
test("an ending for misconduct and its clearing stand in the history, each with who, when, and why", async () => {
  const rows = await historyOf(
    [COMPLETION],
    [],
    [],
    [
      {
        type: "attempt.terminated",
        actor: "stf_joko",
        occurred_at: "2027-01-16T02:41:00Z",
        reason: "A second telephone on the desk",
      },
      {
        type: "attempt.termination_lifted",
        actor: "stf_tuti",
        occurred_at: "2027-01-19T04:12:00Z",
        reason: "The telephone was the invigilator's own",
      },
    ],
  );

  const { types } = EXAMINATIONS.incidents;
  expect(rows).toHaveLength(4);
  expect(rows[0]).toContain(types["attempt.termination_lifted"]);
  expect(rows[0]).toContain("The telephone was the invigilator's own");
  expect(rows[3]).toContain(types.terminated);
  expect(rows[3]).toContain("A second telephone on the desk");
});
