import type { CohortScore } from "@provatia/platform-client";
import { expect, test } from "vitest";

import { ENGLISH as EXAMINATIONS } from "../../../../src/locales/examinations/english.ts";
import { ENGLISH } from "../../../../src/locales/english.ts";
import { INDONESIAN } from "../../../../src/locales/indonesian.ts";
import { LocaleContext } from "../../../../src/locales/localization.tsx";
import { CohortScores } from "../../../../src/screens/examinations/cohort-scores.tsx";
import {
  answerRequests,
  buttonOf,
  linkTo,
  press,
  refused,
  settle,
  shownButton,
  showScreen,
  typeAtOnce,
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

/** platform/staff-interface/examinations#Mean and deviation of the cohort */
test("the screen says how each standardised score is computed, with the mean and the deviation of its cohort", async () => {
  answerRequests(() => ({
    ...DRAFT,
    state: "closed",
    results_released: "by_staff",
    cohort_scores: [
      standardised("PU_STD"),
      standardised("PM_STD"),
      standardised("PK_STD", 50),
    ],
    cohort_scoring: {
      computing: false,
      last_computation: {
        ended_at: "2027-01-11T02:00:00Z",
        bounded: 0,
        compared: [
          {
            target: "PU_STD",
            candidates: 59,
            source_mean: 6.389830508474576,
            source_standard_deviation: 2.603888546864661,
          },
          {
            target: "PM_STD",
            candidates: 31,
            source_mean: -0.25,
            source_standard_deviation: 1.5,
          },
          { target: "PK_STD", candidates: 1 },
        ],
      },
    },
  }));
  const { host } = showScreen(
    <CohortScores id="exm_1" me={{ ...SCORER, scopes: ["results:read"] }} />,
  );
  await expect
    .poll(() =>
      [...host.querySelectorAll("li")].map(({ textContent }) => textContent),
    )
    .toEqual([
      "PU_STD: Computed as 500 + 100 × (RAW − 6.3898305085) ÷ 2.6038885469. Over 59 candidates, RAW has the mean 6.3898305085 and the standard deviation 2.6038885469.",
      "PM_STD: Computed as 500 + 100 × (RAW + 0.25) ÷ 1.5. Over 31 candidates, RAW has the mean -0.25 and the standard deviation 1.5.",
      "PK_STD: Over 1 candidate, RAW does not differ, so the score is the mean of the scale, 50.",
    ]);
});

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

/** platform/staff-interface/examinations#Released since the page was read */
test("scores released since the page was read are computed again once the reader has said why", async () => {
  let isReleased = false;
  answerRequests((path) => {
    if (path.endsWith("/release")) {
      return { released: 312 };
    }
    if (path.endsWith("/cohort-scoring")) {
      isReleased = true;
      return refused(422, "invalid_request", ["/reason"]);
    }
    return {
      ...DRAFT,
      state: "closed",
      ...(isReleased ? { first_released_at: "2027-01-12T02:00:00Z" } : {}),
      cohort_scores: [standardised("PU_STD")],
    };
  });
  const { host } = showScreen(
    <CohortScores
      id="exm_1"
      me={{ ...SCORER, scopes: ["results:read", "results:write"] }}
    />,
  );
  press(await shownButton(host, WORDS.computeAgain));
  const dialog = () => document.querySelector("dialog, [role=alertdialog]");
  await expect
    .poll(() => dialog()?.textContent)
    .toContain("312 results are released.");
  expect(dialog()?.querySelector("textarea")).not.toBeNull();
  expect(document.body.textContent).not.toContain(
    EXAMINATIONS.results.asking.rules["/reason"],
  );
});

/** platform/staff-interface/examinations#Computed again after the release */
test("released cohort scores are computed again once the reader has said why, and read what may change", async () => {
  const sent: unknown[] = [];
  answerRequests((path, body) => {
    if (path.endsWith("/release")) {
      return { released: 312 };
    }
    if (path.endsWith("/cohort-scoring")) {
      const asked = JSON.parse(body ?? "{}") as { readonly reason?: string };
      sent.push(asked);
      return asked.reason === ""
        ? refused(422, "invalid_request", ["/reason"])
        : { computing: true };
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
    .toContain(
      "312 results are released. Their scores and ranks may change, and with them who passes.",
    );
  expect(sent).toEqual([]);

  settle();
  press(buttonOf(dialog() as HTMLElement, WORDS.computeAgain));
  await expect
    .poll(() => dialog()?.textContent)
    .toContain(EXAMINATIONS.results.asking.rules["/reason"]);
  const field = dialog()?.querySelector("textarea") ?? null;
  if (field !== null) {
    typeAtOnce(field, "Two candidates were withdrawn");
  }
  settle();
  press(buttonOf(dialog() as HTMLElement, WORDS.computeAgain));

  await expect
    .poll(() => sent)
    .toEqual([{ reason: "" }, { reason: "Two candidates were withdrawn" }]);
  await expect.poll(dialog).toBeNull();
});

/** platform/staff-interface/examinations#New scale while an interview is taken back */
test("a new scale refused for a released result that lacks a score says what to do, and leads to it by name", async () => {
  answerRequests((path) =>
    path.endsWith("/cohort-scoring")
      ? refused(409, "source_missing", [], ["att_2"])
      : path === "/v1/attempts/att_2/result"
        ? { name: "Rina Halim" }
        : {
            ...DRAFT,
            state: "closed",
            cohort_scores: [standardised("PU_STD")],
          },
  );
  const { host } = showScreen(
    <CohortScores
      id="exm_1"
      me={{ ...SCORER, scopes: ["results:read", "results:write"] }}
    />,
  );
  await expect.poll(() => host.textContent).toContain(WORDS.computeAgain);
  press(buttonOf(host, WORDS.computeAgain));
  await expect
    .poll(() => linkTo(host, "/examinations/exm_1/results/att_2"))
    .toBe("The result of Rina Halim");
  expect(host.textContent).toContain(ENGLISH.problems.source_missing);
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
      last_computation: {
        ended_at: "2027-01-11T02:00:00Z",
        bounded: 0,
        compared: [],
      },
      refused_since: { code: "source_missing", attempt: "att_1" },
    },
  }));
  const { host } = showScreen(
    <CohortScores id="exm_1" me={{ ...SCORER, scopes: ["results:read"] }} />,
  );
  const said = WORDS.refusedSince(WORDS.refusals.source_missing);
  await expect.poll(() => host.textContent).toContain(said);
  expect(host.textContent).not.toContain(WORDS.awaited);
  const link = [...host.querySelectorAll("a")].find(
    ({ textContent }) => textContent === WORDS.itsResult,
  );
  expect(link?.getAttribute("href")).toBe("/examinations/exm_1/results/att_1");
});

/** platform/staff-interface/examinations#Scores beyond what the test allows */
test("the scores written as the lowest or the highest are counted beside the computation", async () => {
  const said = async (bounded: number) => {
    answerRequests(() => ({
      ...DRAFT,
      state: "closed",
      results_released: "by_staff",
      cohort_scores: [standardised("PU_STD")],
      cohort_scoring: {
        computing: false,
        last_computation: {
          ended_at: "2027-01-11T02:00:00Z",
          bounded,
          compared: [],
        },
      },
    }));
    const { host } = showScreen(
      <CohortScores id="exm_1" me={{ ...SCORER, scopes: ["results:read"] }} />,
    );
    await expect.poll(() => host.textContent).toContain(WORDS.lastComputation);
    return host.textContent;
  };
  expect(await said(3)).toContain(
    "The scores of 3 candidates lay beyond the lowest or the highest that the test allows, and are written as that.",
  );
  expect(await said(0)).not.toContain("lay beyond");
});

/** platform/staff-interface/examinations#Standardised scores of a few */
test("the screen says how many candidates the scores compare, and that among a few they say little", async () => {
  const said = async (...counts: readonly number[]) => {
    answerRequests(() => ({
      ...DRAFT,
      state: "closed",
      results_released: "by_staff",
      cohort_scores: [standardised("PU_STD"), standardised("PM_STD")],
      cohort_scoring: {
        computing: false,
        last_computation: {
          ended_at: "2027-01-11T02:00:00Z",
          bounded: 0,
          compared: counts.map((candidates, index) => ({
            target: `PART_${String(index)}`,
            candidates,
          })),
        },
      },
    }));
    const { host } = showScreen(
      <CohortScores id="exm_1" me={{ ...SCORER, scopes: ["results:read"] }} />,
    );
    await expect.poll(() => host.textContent).toContain(WORDS.lastComputation);
    return host.textContent;
  };
  expect(await said(25, 25)).toContain(
    `Standardised scores compare 25 candidates. ${WORDS.comparesFew(30)}`,
  );
  expect(await said(30, 312)).toContain(
    "Standardised scores compare from 30 to 312 candidates",
  );
  expect(await said(30, 0)).not.toContain(WORDS.comparesFew(30));
});
