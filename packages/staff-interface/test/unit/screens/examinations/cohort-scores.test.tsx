import type { CohortScore } from "@provatia/platform-client";
import { expect, test } from "vitest";

import { ENGLISH as EXAMINATIONS } from "../../../../src/locales/examinations/english.ts";
import { INDONESIAN } from "../../../../src/locales/indonesian.ts";
import { LocaleContext } from "../../../../src/locales/localization.tsx";
import { CohortScores } from "../../../../src/screens/examinations/cohort-scores.tsx";
import {
  answerRequests,
  buttonOf,
  press,
  settle,
  showScreen,
} from "../../../support.tsx";
import { DRAFT, refusal } from "./support.ts";

const WORDS = EXAMINATIONS.results.cohort;

/** The scopes and roles of who changes cohort scores. */
const SCORER = {
  assignments: [],
  roles: ["administrator"],
  scopes: ["examinations:write", "content:read"],
} as const;

/** A standardised score, as an examination states it. */
function standardised(target: string, mean = 500): CohortScore {
  return {
    method: "standardised",
    target,
    source: "RAW",
    mean,
    standard_deviation: 100,
  };
}

/**
 * The screen of a draft that states `PU_STD` and `PM_STD`, with the bodies it
 * sends, each answered by `answer` where that gives anything, and with the
 * draft's scores from then on where it does not; `choose` gives it a file.
 */
async function shown(answer: () => unknown = () => undefined) {
  const sent: unknown[] = [];
  let held: unknown = [standardised("PU_STD"), standardised("PM_STD")];
  answerRequests((_, body) => {
    if (body !== undefined) {
      const change = JSON.parse(body) as { readonly cohort_scores: unknown };
      sent.push(change);
      const answered = answer();
      if (answered !== undefined) {
        return answered;
      }
      held = change.cohort_scores;
    }
    return { ...DRAFT, cohort_scores: held };
  });
  const { host } = showScreen(<CohortScores id="exm_1" me={SCORER} />);
  await expect.poll(() => host.querySelectorAll("table").length).toBe(1);
  const choose = (text: string) => {
    const field = host.querySelector<HTMLInputElement>("input[type=file]");
    const chosen = new DataTransfer();
    chosen.items.add(new File([text], "cohort-scores.json"));
    if (field !== null) {
      field.files = chosen.files;
      field.dispatchEvent(new Event("change", { bubbles: true }));
    }
  };
  const targets = () =>
    [...host.querySelectorAll("table")].map((table) =>
      [...table.querySelectorAll("tbody th")].map(
        ({ textContent }) => textContent,
      ),
    );
  return { host, sent, choose, targets };
}

/** platform/staff-interface/examinations#File in the place of the scores stated */
test("a file of cohort scores is shown with what it changes, and takes their place once pressed", async () => {
  const { host, sent, choose, targets } = await shown();
  const scores = [standardised("PU_STD", 510), standardised("BIN_STD")];

  choose(JSON.stringify(scores));

  await expect.poll(targets).toEqual([
    ["PU_STD", "PM_STD"],
    ["PU_STD", "BIN_STD"],
  ]);
  const names = [...host.querySelectorAll("table")].map(
    ({ ariaLabel }) => ariaLabel,
  );
  expect(names).toEqual([WORDS.scores, "cohort-scores.json"]);
  expect(host.textContent).toContain(
    "Other than now: PU_STD. New: BIN_STD. No longer stated: PM_STD.",
  );
  expect(sent).toEqual([]);

  press(buttonOf(host, WORDS.use));

  await expect.poll(targets).toEqual([["PU_STD", "BIN_STD"]]);
  expect(sent).toEqual([{ cohort_scores: scores }]);
});

test("a file that states the same in another order says so", async () => {
  const { host, choose } = await shown();
  const reordered = [standardised("PM_STD"), standardised("PU_STD")].map(
    (score) => Object.fromEntries(Object.entries(score).toReversed()),
  );
  choose(JSON.stringify(reordered));
  await expect.poll(() => host.textContent).toContain(WORDS.unchanged);
});

/** platform/staff-interface/examinations#File that lacks a score */
test("what the test cannot take of a file is said with the score it lacks, until another is chosen", async () => {
  const { host, choose, targets } = await shown(() => {
    const [problem, init] = refusal(422, "invalid_request");
    return Response.json(
      {
        ...problem,
        errors: [
          {
            field: "/cohort_scores",
            detail: "must have a score that targets PM_STD",
          },
        ],
      },
      init,
    );
  });
  choose(JSON.stringify([standardised("PU_STD")]));
  await expect.poll(targets).toHaveLength(2);
  press(buttonOf(host, WORDS.use));

  await expect.poll(() => host.textContent).toContain(WORDS.refusedFile);
  expect(host.textContent).toContain("must have a score that targets PM_STD");
  expect(targets()[0]).toEqual(["PU_STD", "PM_STD"]);

  choose(JSON.stringify([standardised("PM_STD")]));
  await expect.poll(() => host.textContent).not.toContain(WORDS.refusedFile);
});

/** platform/staff-interface/examinations#File of something else */
test.each([
  ["no JSON", "PU_STD,500,100"],
  ["the settings of an examination", '{ "cohort_scores": [] }'],
  ["an empty list", "[]"],
  ["scores that cannot be shown", '[{ "target": { "id": "PU_STD" } }]'],
])(
  "a file with %s is refused at its field, and the scores stay",
  async (_, text) => {
    const { host, choose, targets } = await shown();
    choose(text);
    await expect.poll(() => host.textContent).toContain(WORDS.fileRule);
    expect(targets()).toEqual([["PU_STD", "PM_STD"]]);
    expect(host.textContent).not.toContain(WORDS.use);
  },
);

test("an ability is shown with the parameters it reads, and the section it is of", async () => {
  answerRequests(() => ({
    ...DRAFT,
    cohort_scores: [
      {
        method: "irt_2pl",
        target: "BIN_COHORT",
        discrimination: "A",
        difficulty: "B",
        items_of: "BIN",
        mean: 50,
        standard_deviation: 12.5,
      },
    ],
  }));
  const { host } = showScreen(
    <CohortScores id="exm_1" me={{ ...SCORER, scopes: ["results:read"] }} />,
  );
  await expect
    .poll(() =>
      [...host.querySelectorAll("tbody tr > *")].map(
        ({ textContent }) => textContent,
      ),
    )
    .toEqual(["BIN_COHORT", WORDS.ability("A", "B"), "BIN", "50", "12.5"]);
  expect(host.querySelector("input")).toBeNull();
});

/** platform/staff-interface/examinations#Scale with a decimal */
test("the scale of a cohort score has the decimal mark of the language", async () => {
  const cohort = [{ ...standardised("PU_STD", 50), standard_deviation: 12.5 }];
  answerRequests(() => ({ ...DRAFT, cohort_scores: cohort }));
  const { host } = showScreen(
    <LocaleContext value={{ language: "id", strings: INDONESIAN }}>
      <CohortScores id="exm_1" me={{ ...SCORER, scopes: ["results:read"] }} />
    </LocaleContext>,
  );
  await expect
    .poll(() =>
      [...host.querySelectorAll("tbody td")]
        .slice(-2)
        .map(({ textContent }) => textContent),
    )
    .toEqual(["50", "12,5"]);
});

/** platform/staff-interface/results#Cohort scores after a withdrawal */
test("the cohort scores of a closed examination say beside their computation that withdrawn candidates are left out", async () => {
  answerRequests(() => ({
    ...DRAFT,
    state: "closed",
    cohort_scores: [standardised("PU_STD")],
  }));
  const { host } = showScreen(
    <CohortScores
      id="exm_1"
      me={{ ...SCORER, scopes: ["results:read", "results:write"] }}
    />,
  );
  await expect
    .poll(() => host.textContent)
    .toContain(`${WORDS.withoutWithdrawn}${WORDS.computeAgain}`);
  expect(host.querySelector('[role="status"]')?.nextSibling?.textContent).toBe(
    WORDS.withoutWithdrawn,
  );
});

/** platform/staff-interface/examinations#Computed again after the release */
test("released cohort scores are computed again once the reader has confirmed what may change", async () => {
  const sent: string[] = [];
  answerRequests((path, body) => {
    if (path.endsWith("/release")) {
      return { released: 312 };
    }
    if (path.endsWith("/cohort-scoring")) {
      sent.push(path);
      return { computing: true };
    }
    expect(body).toBeUndefined();
    return {
      ...DRAFT,
      state: "closed",
      first_released_at: "2027-01-12T02:00:00Z",
      cohort_scores: [standardised("PU_STD")],
    };
  });
  const { host } = showScreen(
    <CohortScores
      id="exm_1"
      me={{ ...SCORER, scopes: ["results:read", "results:write"] }}
    />,
  );
  await expect.poll(() => host.textContent).toContain(WORDS.computeAgain);
  const dialog = () => document.querySelector("dialog, [role=alertdialog]");
  await expect
    .poll(() => {
      if (dialog() === null) {
        press(buttonOf(host, WORDS.computeAgain));
      }
      return dialog()?.textContent;
    })
    .toContain("312 results are released.");
  expect(sent).toEqual([]);

  settle();
  press(buttonOf(dialog() as HTMLElement, WORDS.computeAgain));

  await expect.poll(() => sent).toHaveLength(1);
});

/** platform/staff-interface/examinations#Changed result whose score is refused */
test("a changed result whose cohort score was refused is told from every result", async () => {
  answerRequests(() => ({
    ...DRAFT,
    state: "closed",
    results_released: "by_staff",
    first_released_at: "2027-01-12T02:00:00Z",
    cohort_scores: [standardised("PU_STD")],
    cohort_scoring: {
      computing: false,
      last_computation: { ended_at: "2027-01-11T02:00:00Z" },
      refused_since: { code: "score_out_of_range", attempt: "att_1" },
    },
  }));
  const { host } = showScreen(
    <CohortScores id="exm_1" me={{ ...SCORER, scopes: ["results:read"] }} />,
  );
  const said = WORDS.refusedSince(WORDS.refusals.score_out_of_range);
  await expect.poll(() => host.textContent).toContain(said);
  expect(host.textContent).not.toContain(WORDS.awaited);
  const link = [...host.querySelectorAll("a")].find(
    ({ textContent }) => textContent === WORDS.itsResult,
  );
  expect(link?.getAttribute("href")).toBe("/examinations/exm_1/results/att_1");
});
