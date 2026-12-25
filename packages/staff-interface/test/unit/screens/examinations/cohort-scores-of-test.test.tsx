/** What becomes of cohort scores in the forms of an examination. */
import type { CohortScore, Test } from "@provatia/platform-client";
import type { ReactNode } from "react";
import { expect, onTestFinished, test } from "vitest";

import { ENGLISH as EXAMINATIONS } from "../../../../src/locales/examinations/english.ts";
import { ChangeExamination } from "../../../../src/screens/examinations/change.tsx";
import { NewExamination } from "../../../../src/screens/examinations/new.tsx";
import {
  answerRequests,
  press,
  shownButton,
  showScreen,
} from "../../../support.tsx";
import { DRAFT } from "./support.ts";

const WORDS = EXAMINATIONS.examinations;

/** A test titled `title`, which declares no score of its own. */
function titled(id: string, title: string): Test {
  return {
    id,
    title,
    version: 1,
    outcomes: [],
    parts: [],
    timed_units: [],
    candidate_needs: { parts: [], scores: [] },
    device_check: "none",
  };
}

/** The creation, by an administrator, of an examination like {@link DRAFT}. */
const ANOTHER = (
  <NewExamination
    scopes={["content:read", "examinations:write", "results:release"]}
  />
);

/**
 * `form`, of {@link DRAFT}, whose one cohort score is on the scale of the
 * mean 500, or of one like it, with the requests it sends, each answered by
 * `answer`.
 */
function shown(form: ReactNode, answer: () => unknown) {
  const sent: Record<string, unknown>[] = [];
  const tests = [titled(DRAFT.test, "Physics"), titled("tst_2", "Chemistry")];
  answerRequests((path, body) => {
    if (body !== undefined) {
      sent.push(JSON.parse(body) as Record<string, unknown>);
      return answer();
    }
    if (path === `/v1/examinations/${DRAFT.id}`) {
      return {
        ...DRAFT,
        cohort_scores: [
          {
            method: "standardised",
            mean: 500,
            standard_deviation: 100,
            source: "SCORE",
            target: "SCORE_COHORT",
          },
        ],
      };
    }
    return (
      tests.find(({ id }) => path.split("?")[0] === `/v1/tests/${id}`) ?? {
        data: path.startsWith("/v1/tests") ? tests : [],
      }
    );
  });
  window.history.replaceState(null, "", `/examinations/new?like=${DRAFT.id}`);
  onTestFinished(() => window.history.replaceState(null, "", "/"));
  const { host } = showScreen(form);
  const choose = async (before: string, chosen: string) => {
    press(await shownButton(host, before));
    press(await shownButton(document.body, chosen));
    await shownButton(host, chosen);
  };
  const create = async () => {
    press(await shownButton(host, WORDS.whom));
    press(await shownButton(document.body, WORDS.later));
    press(await shownButton(host, WORDS.submitCreate));
  };
  return { host, sent, choose, create };
}

/** platform/staff-interface/examinations#Another examination of another test */
test.for([
  { chosen: "Physics", test: "tst_1", means: [500] },
  { chosen: "Chemistry", test: "tst_2", means: undefined },
])(
  "an examination like another states its cohort scores for the same test, and says that it loses them with another: $chosen",
  async ({ chosen, test: id, means }) => {
    const { host, sent, choose, create } = shown(ANOTHER, () => ({
      ...DRAFT,
      id: "exm_new",
    }));
    const lost = WORDS.cohortLost(1);
    await choose("Physics", "Chemistry");
    expect(host.textContent).toContain(lost);
    await choose("Chemistry", "Physics");
    expect(host.textContent).not.toContain(lost);
    await choose("Physics", chosen);
    await create();
    await expect
      .poll(() => window.location.pathname)
      .toBe("/examinations/exm_new");
    expect(sent[0]).toMatchObject({ test: id });
    const scores = sent[0]?.["cohort_scores"] as CohortScore[] | undefined;
    expect(scores?.map(({ mean }) => mean)).toEqual(means);
  },
);

/** platform/test-templates#Released at completion */
test("a release at completion that the scores of the test refuse is explained beside that choice", async () => {
  const { host, create } = shown(ANOTHER, () =>
    Response.json(
      {
        type: "about:blank",
        title: "Unprocessable Content",
        status: 422,
        code: "invalid_request",
        detail: "a member is invalid",
        errors: [{ field: "/results_released", detail: "must be by_staff" }],
      },
      {
        status: 422,
        headers: { "Content-Type": "application/problem+json" },
      },
    ),
  );
  await create();
  const said = () => host.querySelector<HTMLElement>(".provatia-field-error");
  await expect
    .poll(() => said()?.textContent)
    .toBe(WORDS.rules["/results_released"]);
  expect(said()?.checkVisibility()).toBe(true);
});

/** platform/staff-interface/examinations#Another test for a draft whose cohort scores were changed */
test("the settings of a draft say that its cohort scores go with another test, before that is saved", async () => {
  const { host, sent, choose } = shown(
    <ChangeExamination id={DRAFT.id} scopes={["examinations:write"]} />,
    () => DRAFT,
  );
  const lost = WORDS.cohortLost(1);
  await shownButton(host, "Physics");
  expect(host.textContent).not.toContain(lost);
  await choose("Physics", "Chemistry");
  expect(host.textContent).toContain(lost);
  expect(sent).toEqual([]);
});
