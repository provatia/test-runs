import { expect, onTestFinished, test, vi } from "vitest";
import { userEvent } from "vitest/browser";

import { ENGLISH as EXAMINATIONS } from "../../../../src/locales/examinations/english.ts";
import { CohortScores } from "../../../../src/screens/examinations/cohort-scores.tsx";
import {
  answerRequests,
  buttonOf,
  press,
  showScreen,
} from "../../../support.tsx";
import { DRAFT, refusal } from "./support.ts";

/** The scopes and roles of who changes cohort scores. */
const SCORER = {
  assignments: [],
  roles: ["administrator"],
  scopes: ["examinations:write", "content:read"],
} as const;

test("cohort scores that are saved leave the focus on their button, as numbers, and are changed again", async () => {
  const words = EXAMINATIONS.results.cohort;
  const sent: (string | undefined)[] = [];
  let mean = 500;
  const held = () =>
    Response.json(
      {
        ...DRAFT,
        cohort_scores: [
          {
            method: "standardised",
            target: "UTBK",
            source: "RAW",
            mean,
            standard_deviation: 100,
          },
        ],
      },
      { headers: { ETag: `"${String(mean)}"` } },
    );
  const fetching = vi
    .spyOn(window, "fetch")
    .mockImplementation(async (input, init) => {
      const request = new Request(input, init);
      if (request.method === "PATCH") {
        sent.push(request.headers.get("If-Match") ?? undefined);
        const { cohort_scores: scores } = (await request.json()) as {
          readonly cohort_scores: readonly { readonly mean: number }[];
        };
        mean = scores[0]?.mean ?? 0;
      }
      return held();
    });
  onTestFinished(() => fetching.mockRestore());
  const { host } = showScreen(<CohortScores id="exm_1" me={SCORER} />);
  await expect.poll(() => host.querySelectorAll("fieldset").length).toBe(1);
  const field = () =>
    [...host.querySelectorAll("label")].find(
      ({ textContent }) => textContent === words.mean,
    )?.control as HTMLInputElement;
  await userEvent.fill(field(), "510,0");
  buttonOf(host, words.save).focus();
  press(buttonOf(host, words.save));
  await expect.poll(() => field().value).toBe("510");
  await expect.poll(() => field().closest("[inert]")).toBeNull();
  expect(document.activeElement).toBe(buttonOf(host, words.save));

  await userEvent.fill(field(), "520");
  press(buttonOf(host, words.save));
  await expect.poll(() => sent).toEqual(['"500"', '"510"']);
});

/** platform/staff-interface/accessibility#Mean of a thousand */
test("a mean of a thousand is refused with how it is written, and not saved as 1", async () => {
  const words = EXAMINATIONS.results.cohort;
  const sent: string[] = [];
  const score = {
    method: "standardised",
    target: "UTBK",
    source: "RAW",
    mean: 500,
    standard_deviation: 100,
  };
  answerRequests((_, body) => {
    if (body === undefined) {
      return { ...DRAFT, cohort_scores: [score] };
    }
    sent.push(body);
    const [problem, init] = refusal(422, "invalid_request");
    return Response.json(
      {
        ...problem,
        errors: [{ field: "/cohort_scores/0/mean", detail: "is no number" }],
      },
      init,
    );
  });
  const { host } = showScreen(<CohortScores id="exm_1" me={SCORER} />);
  await expect.poll(() => host.querySelectorAll("fieldset").length).toBe(1);
  const mean = [...host.querySelectorAll("label")].find(
    ({ textContent }) => textContent === words.mean,
  )?.control;
  await userEvent.fill(mean ?? host, "1.000");
  press(buttonOf(host, words.save));

  await expect.poll(() => host.textContent).toContain(words.rules.mean);
  expect(sent).toHaveLength(1);
  expect(sent[0]).toContain('"mean":"1.000"');
});

test("a cohort score removed leaves the focus on the button that adds one", async () => {
  const score = {
    method: "standardised",
    target: "UTBK",
    source: "RAW",
    mean: 500,
    standard_deviation: 100,
  } as const;
  answerRequests(() => ({ ...DRAFT, cohort_scores: [score, score] }));
  const words = EXAMINATIONS.results.cohort;
  const { host } = showScreen(<CohortScores id="exm_1" me={SCORER} />);
  await expect.poll(() => host.querySelectorAll("fieldset").length).toBe(2);
  const remove = buttonOf(host, words.remove(1));
  remove.focus();
  press(remove);
  await expect.poll(() => host.querySelectorAll("fieldset").length).toBe(1);
  expect(document.activeElement).toBe(buttonOf(host, words.add));
});

/** platform/staff-interface/results#Cohort scores after a withdrawal */
test("the cohort scores of a closed examination say beside their computation that withdrawn candidates are left out", async () => {
  const words = EXAMINATIONS.results.cohort;
  answerRequests(() => ({
    ...DRAFT,
    state: "closed",
    cohort_scores: [
      {
        method: "standardised",
        target: "UTBK",
        source: "RAW",
        mean: 500,
        standard_deviation: 100,
      },
    ],
  }));
  const { host } = showScreen(
    <CohortScores
      id="exm_1"
      me={{ ...SCORER, scopes: ["results:read", "results:write"] }}
    />,
  );
  await expect
    .poll(() => host.textContent)
    .toContain(`${words.withoutWithdrawn}${words.computeAgain}`);
});
