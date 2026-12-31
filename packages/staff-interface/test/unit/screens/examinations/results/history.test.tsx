/** How a result came about: who made it what it is, and what each changed. */
import type {
  MarksOfResponse,
  ResultOfOneAttempt,
  Scope,
} from "@provatia/platform-client";
import { expect, test } from "vitest";

import { ENGLISH as COMMON } from "../../../../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../../../../src/locales/examinations/english.ts";
import { AttemptResult } from "../../../../../src/screens/examinations/results/attempt-result.tsx";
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
    withdrawn: false,
    withdrawals: [],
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
): Promise<readonly (string | undefined)[]> {
  answerRequests((path) =>
    path.startsWith("/v1/attempts/")
      ? resultWith(revisions, items)
      : { id: "exm_1", title: "Tryout SKB", state: "closed", data: [] },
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
    },
  ]);

  expect(rows).toHaveLength(4);
  expect(rows[0]).toContain("SKD score changed from 350 to 450");
  expect(rows[0]).toContain("Final score: from 28.455 to 35.727");
  expect(rows[0]).toContain("Typed wrong: the announcement says 450");
  expect(rows[1]).toContain(WORDS.wasReleased);
  expect(rows[2]).toContain("SKD score came in: 350");
  expect(rows[2]).toContain(WORDS.enteredBy);
  expect(rows[2]).toContain("Final score: 28.455");
  expect(rows[3]).toContain(WORDS.revisions.completion);
  expect(rows[3]).toContain("With the test SKB Analis Kebijakan, version 2");
});

/** platform/staff-interface/results#Scores over all candidates computed again */
test("cohort scores computed again stand in the history with what they were", async () => {
  const cohort = { identifier: "PU_STD", label: "Penalaran Umum" };

  const rows = await historyOf([
    COMPLETION,
    {
      number: 2,
      kind: "cohort_scores",
      revised_at: "2027-01-17T02:05:00Z",
      given: [{ ...cohort, after: float(541.29) }],
      changed: [],
      annulled: [],
    },
    {
      number: 3,
      kind: "cohort_scores",
      revised_at: "2027-01-19T02:05:00Z",
      given: [{ ...cohort, before: float(541.29), after: float(548.02) }],
      changed: [],
      annulled: [],
    },
  ]);

  expect(rows).toHaveLength(4);
  expect(rows[2]).toContain(WORDS.revisions.cohort_scores);
  expect(rows[0]).toContain(WORDS.revisions.cohort_scores);
  expect(rows[0]).toContain("Penalaran Umum changed from 541.29 to 548.02");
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

/** A mark and a correction say more than the revisions they made. */
test("a mark and its correction are not said twice", async () => {
  const rows = await historyOf([
    COMPLETION,
    { ...COMPLETION, number: 2, kind: "mark" },
    { ...COMPLETION, number: 3, kind: "correction" },
  ]);

  expect(rows).toHaveLength(2);
});

/** platform/staff-interface/results#Mark its marker changed */
test("a mark that its marker changed says so, and the one in its place does not", async () => {
  const [first, second] = [3, 4].map((score) => ({
    id: `mrk_${String(score)}`,
    marked_by: "stf_ani",
    marked_at: `2027-01-17T02:0${String(score)}:00Z`,
    values: { SCORE: score },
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

test("a mark and a correction that a rescoring has put outside the range say so, and those that count do not", async () => {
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
        refused: "5 exceeds the declared maximum 4",
      },
      {
        id: "mrk_2",
        marked_by: "stf_budi",
        marked_at: "2027-01-17T03:00:00Z",
        values: { SCORE: 3 },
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
        refused: "5 exceeds the declared maximum 4",
      },
    ],
  };
  const essay = { key: "ESSAY", number: 1, outcomes: {}, marks };

  const rows = await historyOf(
    [COMPLETION],
    [essay as unknown as ResultOfOneAttempt["items"][number]],
  );

  const [, corrected, counted, refused] = rows;
  expect(corrected).toContain("corrected to 5");
  expect(corrected).toContain(WORDS.outsideRange);
  expect(counted).toContain("marked 3");
  expect(counted).not.toContain(WORDS.doesNotCount);
  expect(refused).toContain("marked 5");
  expect(refused).toContain(WORDS.doesNotCount);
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
        },
      ],
      corrections: [
        {
          id: "cor_1",
          outcome: "LANGUAGE",
          value: 4,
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

  expect(marked).toContain("Question 3 marked 3 (Content) + 2 (Language)");
  expect(corrected).toContain("Question 3: Language corrected to 4");
});
