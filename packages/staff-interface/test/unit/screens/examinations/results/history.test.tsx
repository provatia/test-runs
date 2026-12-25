/** How a result came about: who made it what it is, and what each changed. */
import type { ResultOfOneAttempt, Scope } from "@provatia/platform-client";
import { expect, test } from "vitest";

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

/** A released result, whose revisions are `revisions`. */
function resultWith(
  revisions: ResultOfOneAttempt["revisions"],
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
    completed_at: "2027-01-16T02:42:00Z",
    released_at: "2027-01-18T03:00:00Z",
    released_by: "stf_eko",
    withdrawn: false,
    withdrawals: [],
    status: "final",
    candidate_outcomes: [],
    outcomes: [],
    sections_cut_short: [],
    engine_outcomes: [],
    revisions,
    items: [],
  };
}

/** The rows of the history of a result with `revisions`, as the role "Results" reads it. */
async function historyOf(
  revisions: ResultOfOneAttempt["revisions"],
): Promise<readonly (string | undefined)[]> {
  answerRequests((path) =>
    path.startsWith("/v1/attempts/")
      ? resultWith(revisions)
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
    },
    {
      number: 3,
      kind: "outcome_given",
      revised_at: "2027-01-18T07:20:00Z",
      given_by: "stf_citra",
      reason: "Typed wrong: the announcement says 450",
      given: [{ ...skd, before: float(350), after: float(450) }],
      changed: [{ ...final, before: float(28.4545), after: float(35.7273) }],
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
    },
    {
      number: 3,
      kind: "cohort_scores",
      revised_at: "2027-01-19T02:05:00Z",
      given: [{ ...cohort, before: float(541.29), after: float(548.02) }],
      changed: [],
    },
  ]);

  expect(rows).toHaveLength(4);
  expect(rows[2]).toContain(WORDS.revisions.cohort_scores);
  expect(rows[0]).toContain(WORDS.revisions.cohort_scores);
  expect(rows[0]).toContain("Penalaran Umum changed from 541.29 to 548.02");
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
