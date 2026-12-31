/** What the screens of an examination show of what the results role lacks. */
import type { Me } from "@provatia/platform-client";
import type { ReactNode } from "react";
import { expect, test } from "vitest";

import { ENGLISH } from "../../../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../../../src/locales/examinations/english.ts";
import { CohortScores } from "../../../../src/screens/examinations/cohort-scores.tsx";
import { ExaminationScreen } from "../../../../src/screens/examinations/examination.tsx";
import { Examinations } from "../../../../src/screens/examinations/list.tsx";
import { ExaminationResults } from "../../../../src/screens/examinations/results/examination-results.tsx";
import { answerRequests, showScreen } from "../../../support.tsx";
import { DRAFT } from "./support.ts";

const RESULTS = {
  assignments: [],
  roles: ["results"],
  scopes: [
    "examinations:read",
    "marks:read",
    "results:read",
    "results:release",
  ],
} satisfies Partial<Me>;

/** A closed examination whose cohort scores were refused, and rescored. */
const REFUSED = {
  ...DRAFT,
  state: "closed",
  results_released: "by_staff",
  entries: 30,
  entries_unreleased: 30,
  cohort_scores: [
    {
      method: "standardised",
      target: "SCORE_STD",
      source: "SCORE",
      mean: 500,
      standard_deviation: 100,
    },
  ],
  cohort_scores_refused: "source_missing",
  cohort_scoring: {
    computing: false,
    last_computation: {
      ended_at: "2027-01-12T08:00:00Z",
      bounded: 0,
      compared: [],
      refusal: { code: "source_missing", attempt: "att_3" },
    },
  },
  replacements: [
    { item: "itm_1", title: "Red planet", qti_identifier: "red", version: 2 },
  ],
};

/**
 * What `screen` shows of `examination` once it says `said`, its filled buttons
 * and links.
 */
async function shown(
  screen: ReactNode,
  said: string,
  examination: object = REFUSED,
) {
  answerRequests((path) =>
    path.endsWith("/release")
      ? {
          releasable: 0,
          releasable_entries: [],
          releasable_with_incidents: [],
          not_final: 30,
          released: 0,
          results: 30,
          not_rescored: 0,
          keys_to_check: [],
          keys_unchecked: [],
          keys_counted: true,
          wrong_options_lead: false,
        }
      : path.endsWith("/results") || path.startsWith("/v1/examinations?")
        ? { data: path.includes("awaiting=true") ? [examination] : [] }
        : examination,
  );
  const { host } = showScreen(screen);
  await expect.poll(() => host.textContent).toContain(said);
  return {
    text: host.textContent,
    filled: host.querySelectorAll('[data-variant="primary"]').length,
    links: [...host.querySelectorAll("a")].map((link) =>
      link.getAttribute("href"),
    ),
  };
}

/** platform/staff-interface/examinations#Refused cohort scores that another must mend */
test("cohort scores refused are explained to the results role, which is offered no filled button and no computation", async () => {
  const why = EXAMINATIONS.examinations.cohortRefused(
    EXAMINATIONS.results.cohort.refusals.source_missing,
  );
  const address = "/examinations/exm_1/cohort-scores";

  const list = await shown(<Examinations scopes={RESULTS.scopes} />, why);
  const page = await shown(<ExaminationScreen id="exm_1" me={RESULTS} />, why);
  const scores = await shown(
    <CohortScores id="exm_1" me={RESULTS} />,
    EXAMINATIONS.results.cohort.lastComputation,
  );

  for (const { filled, links } of [list, page]) {
    expect(filled).toBe(0);
    expect(links).toContain(address);
  }
  expect(scores.text).toContain(
    EXAMINATIONS.results.cohort.refusals.source_missing,
  );
  expect(scores.text).not.toContain(EXAMINATIONS.results.cohort.computeAgain);
});

/** platform/staff-interface/results#Computation refused */
test("the results of an examination whose cohort scores were refused say that they wait, and lead to what mends it", async () => {
  const { cohort } = EXAMINATIONS.results;

  const results = await shown(
    <ExaminationResults id="exm_1" scopes={RESULTS.scopes} />,
    cohort.awaited,
  );
  const scores = await shown(
    <CohortScores id="exm_1" me={RESULTS} />,
    cohort.awaited,
  );

  expect(results.links).toContain("/examinations/exm_1/cohort-scores");
  expect(scores.text).toContain(cohort.refusals.source_missing);
  expect(scores.text).toContain(cohort.give);
  expect(scores.links).toContain("/examinations/exm_1/results/att_3");
});

/** platform/staff-interface/examinations#Results that wait for others */
test("the results role is told how many results wait for a mark or a score, and is led to a release only while one is final", async () => {
  const { toRelease, awaitScore, release, lookAndRelease } =
    EXAMINATIONS.examinations;
  const closed = {
    ...DRAFT,
    state: "closed",
    entries: 30,
    entries_unreleased: 30,
    entries_not_final: 3,
  };
  const waits = { ...closed, entries_unreleased: 3 };
  const list = <Examinations scopes={RESULTS.scopes} />;
  const page = <ExaminationScreen id="exm_1" me={RESULTS} />;
  for (const [screen, button] of [
    [list, release],
    [page, lookAndRelease],
  ] as const) {
    const some = await shown(screen, awaitScore(3), closed);
    expect(some.text).toContain(toRelease(27));
    expect(some.text).toContain(button);
    const none = await shown(screen, awaitScore(3), waits);
    expect(none.text).not.toContain(toRelease(3));
    expect(none.text).not.toContain(button);
  }
});

/** platform/staff-interface/navigation#Every address as every role */
test("the results role is led neither to the candidates of an examination nor to a version of a question", async () => {
  const page = await shown(
    <ExaminationScreen id="exm_1" me={RESULTS} />,
    EXAMINATIONS.results.title,
  );
  const results = await shown(
    <ExaminationResults id="exm_1" scopes={RESULTS.scopes} />,
    ENGLISH.content.versionNumber(2),
  );

  expect(page.links).not.toContain("/examinations/exm_1/candidates");
  expect(results.text).toContain("red");
  expect(results.links).toEqual([
    "/examinations/exm_1",
    "/examinations/exm_1/cohort-scores",
  ]);
});
