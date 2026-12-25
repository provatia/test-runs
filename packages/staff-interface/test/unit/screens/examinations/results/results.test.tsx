import "../../../../../src/screens/examinations/examinations.css";

import type { ResultsOfEntry, Scope } from "@provatia/platform-client";
import { expect, onTestFinished, test, vi } from "vitest";

import { ENGLISH } from "../../../../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../../../../src/locales/examinations/english.ts";
import { AttemptResult } from "../../../../../src/screens/examinations/results/attempt-result.tsx";
import { ExaminationResults } from "../../../../../src/screens/examinations/results/examination-results.tsx";
import { shownMoment } from "../../../../../src/time/shown.ts";
import {
  answerRequests,
  buttonOf,
  heldAnswer,
  shownButton,
  showScreen,
} from "../../../../support.tsx";

const WORDS = EXAMINATIONS.results;

/** An entry whose report was withdrawn after a correction, and issued again. */
const CORRECTED: ResultsOfEntry = {
  entry: "ent_1",
  name: "Budi Santoso",
  reference: "2027-0042",
  released_at: "2027-02-03T08:00:00Z",
  withdrawn: false,
  rank: { attempt: "att_1", rank: 1, ranked: 2 },
  attempts: [
    {
      attempt: "att_1",
      number: 1,
      started_at: "2027-02-01T08:00:00Z",
      completed_at: "2027-02-01T09:00:00Z",
      status: "final",
      outcomes: [],
      sections_cut_short: [],
      terminated: false,
      not_rescored: false,
    },
  ],
  reports: [
    {
      number: "7K3M9QX2T4HW8RNC",
      state: "withdrawn",
      issued_at: "2027-02-03T08:00:30Z",
      withdrawn_at: "2027-02-03T10:00:00Z",
    },
    {
      number: "4PQR8MZ3K7WD2HXT",
      state: "issued",
      issued_at: "2027-02-03T10:00:20Z",
    },
  ],
};

/** The closed examination whose results are shown. */
const CLOSED = {
  id: "exm_1",
  title: "Tryout SKD 3",
  state: "closed",
  replacements: [],
};

/** The results of an examination of the entry `CORRECTED` alone. */
function correctedShown(): HTMLElement {
  answerRequests((path) =>
    path.endsWith("/results")
      ? { data: [CORRECTED] }
      : path.endsWith("/release")
        ? {
            releasable: 0,
            releasable_entries: [],
            not_final: 0,
            released: 1,
            results: 1,
            not_rescored: 0,
          }
        : CLOSED,
  );
  return showScreen(<ExaminationResults id="exm_1" scopes={["results:read"]} />)
    .host;
}

/** platform/score-reports#Report replaced after a correction */
test("an entry's results list each of its score reports with its number, its state, and its times", async () => {
  const host = correctedShown();
  const reports = () =>
    [...host.querySelectorAll(".provatia-row-note li")].map(
      ({ textContent }) => textContent,
    );
  await expect.poll(reports).toHaveLength(2);
  expect(reports()).toEqual([
    WORDS.reportWithdrawn(
      "7K3M 9QX2 T4HW 8RNC",
      shownMoment("2027-02-03T08:00:30Z", "en", false),
      shownMoment("2027-02-03T10:00:00Z", "en", false),
    ),
    WORDS.reportIssued(
      "4PQR 8MZ3 K7WD 2HXT",
      shownMoment("2027-02-03T10:00:20Z", "en", false),
    ),
  ]);
});

test("an entry's note ends at its rank, and its score reports stand apart from it", async () => {
  const host = correctedShown();
  const note = () => host.querySelector(".provatia-row-note > p");
  await expect.poll(() => note()?.textContent).toBeDefined();
  expect(note()?.textContent).toBe(
    [CORRECTED.reference, WORDS.isReleased, WORDS.rankOf(1, 2)].join(", "),
  );
});

/** platform/staff-interface/results#Attempt ended for misconduct */
test("a terminated attempt is said to be ended for misconduct, and names no rank", async () => {
  const ended = {
    entry: "ent_2",
    name: "Citra Dewi",
    reference: "2027-0043",
    released_at: "2027-02-03T08:00:00Z",
    withdrawn: false,
    attempts: CORRECTED.attempts.map((attempt) => ({
      ...attempt,
      attempt: "att_2",
      terminated: true,
    })),
    reports: [],
  } satisfies ResultsOfEntry;
  answerRequests((path) =>
    path.endsWith("/results")
      ? { data: [CORRECTED, ended] }
      : path.endsWith("/release")
        ? {
            releasable: 0,
            releasable_entries: [],
            not_final: 0,
            released: 2,
            results: 2,
            not_rescored: 0,
          }
        : CLOSED,
  );
  const { host } = showScreen(
    <ExaminationResults id="exm_1" scopes={["results:read"]} />,
  );
  const notes = () =>
    [...host.querySelectorAll(".provatia-row-note > p")].map(
      ({ textContent }) => textContent,
    );
  await expect
    .poll(notes)
    .toEqual([
      [CORRECTED.reference, WORDS.isReleased, WORDS.rankOf(1, 2)].join(", "),
      [ended.reference, WORDS.isTerminated, WORDS.isReleased].join(", "),
    ]);
});

/** What the results of an examination of `count` final results ask for. */
async function askedFor(count: number): Promise<readonly string[]> {
  const entries = Array.from(
    { length: count },
    (_, index) => `ent_${String(index)}`,
  );
  // A page holds 100 entries, of which each but the last says the next.
  const pages = Math.ceil(count / 100);
  const pageOf = (path: string) =>
    Number(new URL(path, window.location.href).searchParams.get("cursor"));
  const asked = answerRequests((path) =>
    path.startsWith("/v1/examinations/exm_1/results")
      ? {
          data: [CORRECTED],
          ...(pageOf(path) + 1 < pages
            ? { next_cursor: String(pageOf(path) + 1) }
            : {}),
        }
      : path.endsWith("/release")
        ? {
            releasable: count,
            releasable_entries: entries,
            not_final: 0,
            released: 0,
            results: count,
            not_rescored: 0,
          }
        : CLOSED,
  );
  const { host, show } = showScreen(
    <ExaminationResults id="exm_1" scopes={["results:read"]} />,
  );
  await expect.poll(() => host.textContent).toContain(WORDS.readyCount(count));
  show(null);
  return [...asked()].sort();
}

test("the results of an examination ask for one page and the counts, as many requests for 3,000 as for 30", async () => {
  const fewer = await askedFor(30);
  const more = await askedFor(3_000);

  expect(fewer).toEqual(more);
  expect(fewer).toEqual([
    "/v1/examinations/exm_1",
    "/v1/examinations/exm_1/release",
    "/v1/examinations/exm_1/results",
  ]);
});

/** platform/staff-interface/results#Section cut short */
test("a result whose section the CAT engine's failure cut short says so in the list, and names the section where it is read", async () => {
  const [attempt] = CORRECTED.attempts;
  const outline = heldAnswer();
  answerRequests((path) =>
    path.endsWith("/results")
      ? {
          data: [
            {
              ...CORRECTED,
              attempts: [{ ...attempt, sections_cut_short: ["S1"] }],
            },
          ],
        }
      : path.endsWith("/release")
        ? {
            releasable: 0,
            releasable_entries: [],
            not_final: 0,
            released: 1,
            results: 1,
            not_rescored: 0,
          }
        : path.startsWith("/v1/attempts/")
          ? {
              ...attempt,
              examination: "exm_1",
              examination_title: CLOSED.title,
              name: CORRECTED.name,
              reference: CORRECTED.reference,
              withdrawn: false,
              withdrawals: [],
              engine_outcomes: [],
              items: [],
              revisions: [],
              sections_cut_short: ["S1"],
            }
          : path.startsWith("/v1/tests/")
            ? outline.answer
            : { ...CLOSED, test: "tst_1" },
  );
  const list = showScreen(
    <ExaminationResults id="exm_1" scopes={["results:read"]} />,
  ).host;
  await expect.poll(() => list.textContent).toContain(WORDS.isCutShort);

  const resultFor = (scopes: Parameters<typeof AttemptResult>[0]["scopes"]) =>
    showScreen(<AttemptResult examination="exm_1" id="att_1" scopes={scopes} />)
      .host;
  const titled = resultFor([
    "results:read",
    "examinations:read",
    "content:read",
  ]);
  // Until its title is read, the section has its place, and nothing in it.
  const said = () =>
    [...titled.querySelectorAll("p")].find((paragraph) =>
      ["S1", "Planets"].map(WORDS.cutShort).includes(paragraph.textContent),
    );
  await expect.poll(said).toBeDefined();
  expect(said()?.checkVisibility({ visibilityProperty: true })).toBe(false);
  await outline.give({
    parts: [{ sections: [{ identifier: "S1", title: "Planets" }] }],
  });
  await expect.poll(() => said()?.textContent).toBe(WORDS.cutShort("Planets"));
  expect(said()?.checkVisibility({ visibilityProperty: true })).toBe(true);
  const named = resultFor(["results:read"]);
  await expect.poll(() => named.textContent).toContain(WORDS.cutShort("S1"));
});

/**
 * platform/staff-interface/results#Results that kept a score
 * platform/staff-interface/results#Rescoring that left a score
 * platform/staff-interface/results#Rescoring with a version that shows other numbers
 */
test("a score a rescoring left is counted, found, and explained with its question, which leads to another rescoring", async () => {
  const other = {
    ...CORRECTED,
    entry: "ent_2",
    name: "Citra Dewi",
    reference: "2027-0043",
    attempts: CORRECTED.attempts.map((attempt) => ({
      ...attempt,
      attempt: "att_2",
    })),
  } satisfies ResultsOfEntry;
  const left = {
    ...CORRECTED,
    attempts: CORRECTED.attempts.map((attempt) => ({
      ...attempt,
      not_rescored: true,
    })),
  } satisfies ResultsOfEntry;
  const question = {
    key: "I1",
    number: 1,
    item: "itm_1",
    version: 1,
    outcomes: { SCORE: { base: { float: 0.5 } } },
    duration: 40,
  };
  answerRequests((path) =>
    path.includes("/results")
      ? {
          data: path.endsWith("/results?not_rescored=true")
            ? [left]
            : [left, other],
        }
      : path.endsWith("/release")
        ? {
            releasable: 0,
            releasable_entries: [],
            not_final: 0,
            released: 2,
            results: 2,
            not_rescored: 1,
          }
        : path.startsWith("/v1/attempts/")
          ? {
              ...left.attempts[0],
              examination: "exm_1",
              examination_title: CLOSED.title,
              name: left.name,
              reference: left.reference,
              withdrawn: false,
              withdrawals: [],
              engine_outcomes: [],
              revisions: [],
              items: [
                {
                  ...question,
                  not_rescored: { version: 2, reason: "tried_more_than_once" },
                },
                {
                  ...question,
                  key: "I2",
                  number: 2,
                  item: "itm_2",
                  not_rescored: { version: 2, reason: "shown_otherwise" },
                },
                {
                  ...question,
                  key: "I3",
                  number: 3,
                  item: "itm_3",
                  not_rescored: { version: 2, reason: "score_out_of_range" },
                },
                { ...question, key: "I4", number: 4, item: "itm_4" },
              ],
            }
          : CLOSED,
  );
  const { host } = showScreen(
    <ExaminationResults id="exm_1" scopes={["results:read"]} />,
  );
  const rows = () =>
    [...host.querySelectorAll(".provatia-row-note > p")].map(
      ({ textContent }) => textContent.includes(WORDS.isNotRescored),
    );
  await expect.poll(rows).toEqual([true, false]);
  expect(host.textContent).toContain(WORDS.notRescoredCount(1));
  buttonOf(host, WORDS.showNotRescored).click();
  await expect.poll(rows).toEqual([true]);
  buttonOf(host, WORDS.showEveryResult).click();
  await expect.poll(rows).toEqual([true, false]);

  const reasons = [
    "tried_more_than_once",
    "shown_otherwise",
    "score_out_of_range",
  ] as const;
  const questionsFor = async (scopes: readonly Scope[]) => {
    const { host: result } = showScreen(
      <AttemptResult examination="exm_1" id="att_1" scopes={scopes} />,
    );
    const said = () =>
      [...result.querySelectorAll(".staff-questions .staff-section")].map(
        (section) => ({
          why: reasons.filter((reason) =>
            section.textContent.includes(WORDS.notRescored[reason](2)),
          ),
          remedy: reasons.filter((reason) =>
            section.textContent.includes(WORDS.notRescoredRemedies[reason]),
          ),
          rescoring: section
            .querySelector(".staff-actions a")
            ?.getAttribute("href"),
        }),
      );
    await expect.poll(said).toHaveLength(4);
    return said();
  };
  const scored = { why: [], remedy: [], rescoring: undefined };
  expect(await questionsFor(["results:read", "results:write"])).toEqual([
    {
      why: ["tried_more_than_once"],
      remedy: ["tried_more_than_once"],
      rescoring: "/examinations/exm_1/results/rescoring?item=itm_1",
    },
    {
      why: ["shown_otherwise"],
      remedy: ["shown_otherwise"],
      rescoring: "/examinations/exm_1/results/rescoring?item=itm_2",
    },
    {
      why: ["score_out_of_range"],
      remedy: ["score_out_of_range"],
      rescoring: "/examinations/exm_1/results/rescoring?item=itm_3",
    },
    scored,
  ]);
  expect(await questionsFor(["results:read"])).toEqual([
    { why: ["tried_more_than_once"], remedy: [], rescoring: undefined },
    { why: ["shown_otherwise"], remedy: [], rescoring: undefined },
    { why: ["score_out_of_range"], remedy: [], rescoring: undefined },
    scored,
  ]);
});

/** platform/staff-interface/loading#Result of many questions opened */
test("a question of a result is asked for once it is near what is shown", async () => {
  const questions = Array.from({ length: 40 }, (_, index) => ({
    key: `I${String(index + 1)}`,
    number: index + 1,
    item: `itm_${String(index + 1)}`,
    version: 1,
    outcomes: {},
    duration: 40,
  }));
  const asked = answerRequests((path) =>
    path.includes("/items/")
      ? { title: "Red planet", stimuli: [], responses: {}, outcomes: [] }
      : {
          ...CORRECTED.attempts[0],
          examination: "exm_1",
          examination_title: CLOSED.title,
          name: CORRECTED.name,
          reference: CORRECTED.reference,
          withdrawn: false,
          withdrawals: [],
          engine_outcomes: [],
          revisions: [],
          items: questions,
        },
  );
  const { host } = showScreen(
    <AttemptResult
      examination="exm_1"
      id="att_1"
      scopes={["results:read", "content:read"]}
    />,
  );
  const last = "/v1/attempts/att_1/result/items/I40";
  await expect.poll(asked).toContain("/v1/attempts/att_1/result/items/I1");
  expect(asked()).not.toContain(last);

  host.querySelector(".staff-questions > :last-child")?.scrollIntoView();
  await expect.poll(asked).toContain(last);
});

/** platform/staff-interface/results#Results that kept a score */
test("a score left is counted when the platform learns of it after the rescoring was seen to end", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  onTestFinished(() => {
    vi.useRealTimers();
  });
  let rescoring: object | undefined = {
    attempts_rescored: 1,
    attempts_remaining: 1,
    attempts_skipped: 0,
  };
  let left = 0;
  const asked = answerRequests((path) =>
    path.endsWith("/results")
      ? { data: [CORRECTED] }
      : path.endsWith("/release")
        ? {
            releasable: 0,
            releasable_entries: [],
            not_final: 0,
            released: 1,
            results: 1,
            not_rescored: left,
          }
        : { ...CLOSED, rescoring },
  );
  const counted = () =>
    asked().filter((path) => path.endsWith("/release")).length;
  const { host } = showScreen(
    <ExaminationResults id="exm_1" scopes={["results:read"]} />,
  );
  await vi.waitFor(() => {
    expect(host.textContent).toContain(WORDS.rescoringProgress(1, 2, 0));
  });
  rescoring = undefined;
  await vi.advanceTimersByTimeAsync(2000);
  await vi.waitFor(() => expect(counted()).toBe(2));
  expect(host.textContent).not.toContain(WORDS.notRescoredCount(1));

  left = 1;
  await vi.advanceTimersByTimeAsync(2000);

  await vi.waitFor(() => {
    expect(host.textContent).toContain(WORDS.notRescoredCount(1));
  });
  await vi.advanceTimersByTimeAsync(60_000);
  expect(counted()).toBe(3);
});

/** platform/staff-interface/results#Results of two examinations to be ranked together */
test("the download says that standardised scores compare within one examination, where it holds one", async () => {
  const more = async (method: "standardised" | "irt_2pl") => {
    answerRequests((path) =>
      path.endsWith("/results")
        ? { data: [] }
        : path.endsWith("/release")
          ? { releasable_entries: [], not_final: 0, released: 0, results: 0 }
          : { ...CLOSED, cohort_scores: [{ method }] },
    );
    const { host } = showScreen(
      <ExaminationResults id="exm_1" scopes={["results:read"]} />,
    );
    (await shownButton(host, ENGLISH.more)).click();
    const shown = host.querySelector("[popover]");
    await expect.poll(() => shown?.textContent).toContain(WORDS.export);
    return shown?.textContent;
  };

  expect(await more("standardised")).toContain(WORDS.exportStandardised);
  expect(await more("irt_2pl")).not.toContain(WORDS.exportStandardised);
});

/** platform/staff-interface/results#Download chosen */
test("the download as QTI says how many results it holds, and that it names nobody", async () => {
  const shownTo = async (scopes: readonly Scope[], results: number) => {
    answerRequests((path) =>
      path.endsWith("/results")
        ? { data: [CORRECTED] }
        : path.endsWith("/release")
          ? {
              releasable: 0,
              releasable_entries: [],
              not_final: 0,
              released: 1,
              results,
              not_rescored: 0,
            }
          : CLOSED,
    );
    const { host } = showScreen(
      <ExaminationResults id="exm_1" scopes={scopes} />,
    );
    await expect.poll(() => host.textContent).toContain(CORRECTED.name);
    buttonOf(host, ENGLISH.more).click();
    const more = host.querySelector("[popover]");
    await expect.poll(() => more?.textContent).toContain(WORDS.export);
    return more?.textContent;
  };
  const both: readonly Scope[] = ["results:read", "content:read"];
  const whole = await shownTo(both, 12);
  expect(whole).toContain(WORDS.exportDocuments(12));
  expect(whole).toContain(WORDS.documentsPurpose);
  expect(await shownTo(["results:read"], 1)).toContain(
    WORDS.documentsPurposeWithoutAnswers,
  );
  expect(await shownTo(both, 0)).not.toContain(WORDS.documentsPurpose);
});
