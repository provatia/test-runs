import "../../../../../src/screens/examinations/examinations.css";

import type {
  ExaminationInFull,
  ReleaseCounts,
  ResultsOfEntry,
  Scope,
} from "@provatia/platform-client";
import { expect, onTestFinished, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";

import { ENGLISH } from "../../../../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../../../../src/locales/examinations/english.ts";
import { INDONESIAN as EXAMINATIONS_IN_INDONESIAN } from "../../../../../src/locales/examinations/indonesian.ts";
import { INDONESIAN } from "../../../../../src/locales/indonesian.ts";
import { LocaleContext } from "../../../../../src/locales/localization.tsx";
import { AttemptResult } from "../../../../../src/screens/examinations/results/attempt-result.tsx";
import { ExaminationResults } from "../../../../../src/screens/examinations/results/examination-results.tsx";
import { shownMoment } from "../../../../../src/time/shown.ts";
import { Toasts } from "../../../../../src/toast.tsx";
import { NO_RESULT } from "../../../../release-counts.ts";
import { localTimeZone } from "@provatia/player-components/time-zone";
import {
  answerRequests,
  buttonOf,
  cellsOf,
  heldAnswer,
  press,
  refused,
  savedFiles,
  settle,
  shownButton,
  showScreen,
} from "../../../../support.tsx";
import { roomWith } from "../support.ts";

const WORDS = EXAMINATIONS.results;

/** An entry whose report was withdrawn after a correction, and issued again. */
const CORRECTED: ResultsOfEntry = {
  entry: "ent_1",
  name: "Budi Santoso",
  reference: "2027-0042",
  released_at: "2027-02-03T08:00:00Z",
  withdrawn: false,
  rank: { attempt: "att_1", rank: 1, ranked: 2, final: true, to_rank: 0 },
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

/** What the API says of an attempt's result besides the attempt itself. */
const RESULT = {
  examination: "exm_1",
  examination_title: "Tryout SKD 3",
  test_title: "SKD CPNS",
  test_version: 2,
  name: CORRECTED.name,
  reference: CORRECTED.reference,
  attempts: [{ attempt: "att_1", number: 1, ranked: false }],
  terminated: false,
  withdrawn: false,
  withdrawals: [],
  terminations: [],
  cancellable: false,
  candidate_outcomes: [],
  engine_outcomes: [],
  items: [],
  revisions: [],
};

/** The closed examination whose results are shown. */
const CLOSED = {
  id: "exm_1",
  title: "Tryout SKD 3",
  state: "closed",
  replacements: [],
};

/** What is left to release where the one result there is has been released. */
const RELEASED = { ...NO_RESULT, released: 1, results: 1 };

/** The results of an examination of the entry `CORRECTED` alone. */
function correctedShown(): HTMLElement {
  answerRequests((path) =>
    path.endsWith("/results")
      ? { data: [CORRECTED] }
      : path.endsWith("/release")
        ? RELEASED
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
      shownMoment("2027-02-03T08:00:30Z", "en"),
      shownMoment("2027-02-03T10:00:00Z", "en"),
    ),
    WORDS.reportIssued(
      "4PQR 8MZ3 K7WD 2HXT",
      shownMoment("2027-02-03T10:00:20Z", "en"),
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

/** platform/staff-interface/results#Rank by a score over all candidates */
test("the results of an examination that ranks show the score that ranks beside each rank, and not the total", async () => {
  const ranked = (
    entry: string,
    total: number,
    [rank, standardised]: readonly [number, number | null],
  ): ResultsOfEntry => ({
    entry,
    name: entry,
    reference: entry,
    withdrawn: false,
    rank: { attempt: entry, rank, ranked: 3, final: true, to_rank: 0 },
    attempts: CORRECTED.attempts.map((attempt) => ({
      ...attempt,
      attempt: entry,
      outcomes: [
        {
          identifier: "SCORE",
          value: { base: { float: total } },
          maximum: 500,
        },
        {
          identifier: "TPS",
          label: "Scholastic",
          value: {
            base: standardised === null ? null : { float: standardised },
          },
          minimum: 200,
          maximum: 1000,
        },
      ],
    })),
    reports: [],
  });
  const examinationShown = (outcomes: readonly string[]) => {
    answerRequests((path) =>
      path.endsWith("/results")
        ? {
            data: [
              ranked("Ani", 95, [1, 612.4]),
              ranked("Budi", 125, [2, 480.2]),
              ranked("Citra", 130, [3, null]),
            ],
          }
        : path.endsWith("/release")
          ? { ...RELEASED, released: 0, results: 3 }
          : { ...CLOSED, rank: { outcomes, shown_to_candidates: false } },
    );
    const { host, show } = showScreen(
      <ExaminationResults id="exm_1" scopes={["results:read"]} />,
    );
    const scores = () =>
      [...host.querySelectorAll(".provatia-row-value")].map(
        ({ textContent }) => textContent,
      );
    return { scores, show };
  };

  const byCohort = examinationShown(["TPS", "SCORE"]);
  await expect
    .poll(byCohort.scores)
    .toEqual([
      "Scholastic: 612.4 on a scale from 200 to 1,000",
      "Scholastic: 480.2 on a scale from 200 to 1,000",
      `Scholastic: ${WORDS.noValue}`,
    ]);
  byCohort.show(null);
  const byTotal = examinationShown(["SCORE"]);
  await expect
    .poll(byTotal.scores)
    .toEqual(
      ["95", "125", "130"].map((total) =>
        WORDS.score(WORDS.scoreOf(total, "500")),
      ),
    );
});

/** platform/staff-interface/results#Results released as each candidate ends */
test("the results of an open examination say that they are released once it is closed only where staff release them", async () => {
  const leadOf = async (releasedBy: string) => {
    answerRequests((path) =>
      path.endsWith("/results")
        ? { data: [CORRECTED] }
        : path.endsWith("/release")
          ? { ...RELEASED, released: 3, results: 3 }
          : { ...CLOSED, state: "published", results_released: releasedBy },
    );
    const { host, show } = showScreen(
      <ExaminationResults id="exm_1" scopes={["results:read"]} />,
    );
    const lead = () => host.querySelector(".staff-lead")?.textContent;
    await expect.poll(lead).toContain(WORDS.releasedCount(3));
    const said = lead();
    show(null);
    return said;
  };

  expect(await leadOf("at_completion")).toBe(WORDS.releasedCount(3));
  expect(await leadOf("by_staff")).toBe(
    `${WORDS.releasedCount(3)} ${WORDS.releasedOnceClosed}`,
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
        ? { ...RELEASED, released: 2, results: 2 }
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
            ...RELEASED,
            releasable: count,
            releasable_entries: entries,
            released: 0,
            results: count,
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

test("a release of a result that is not final any more says that none was released, and not which by its identifier", async () => {
  answerRequests((path, body) =>
    body !== undefined
      ? refused(409, "result_not_final", ["/entries/0"])
      : path.endsWith("/results")
        ? { data: [CORRECTED] }
        : path.endsWith("/release")
          ? { ...RELEASED, releasable: 1, releasable_entries: ["ent_1"] }
          : CLOSED,
  );
  const { host } = showScreen(
    <ExaminationResults
      id="exm_1"
      scopes={["results:read", "results:release"]}
    />,
  );
  press(await shownButton(host, WORDS.release(1)));
  const dialog = page.getByRole("alertdialog");
  await expect.element(dialog).toBeVisible();
  settle();
  await dialog.getByRole("button", { name: WORDS.release(1) }).click();
  await expect
    .poll(() => host.querySelector("[role=alert]")?.textContent)
    .toBe(WORDS.notFinal(false));
});

/** The results of Ani to Dewi, as a list answers them. */
const FOUR = ["Ani", "Budi", "Citra", "Dewi"].map((name) => ({
  ...CORRECTED,
  entry: `ent_${name}`,
  name,
  attempts: CORRECTED.attempts.map((attempt) => ({
    ...attempt,
    attempt: `att_${name}`,
  })),
}));

/**
 * Answers for the examination whose results `FOUR` are final, until `change`
 * says what a colleague has done: whose are to release then, whose are held
 * back, and what each other entry is. Returns what is sent.
 */
function answerForFour(): {
  readonly sent: (readonly [string, unknown])[];
  readonly change: (since: {
    readonly releasable: readonly string[];
    readonly held?: readonly string[];
    readonly others: Readonly<Record<string, object>>;
  }) => void;
} {
  const sent: (readonly [string, unknown])[] = [];
  let releasable = FOUR.map(({ entry }) => entry);
  let held: readonly string[] = [];
  let others: Readonly<Record<string, object>> = {};
  answerRequests((path, body) => {
    const [, entry] = /\/entries\/(.+)$/u.exec(path) ?? [];
    if (body !== undefined) {
      const asked = JSON.parse(body) as { readonly entries: string[] };
      sent.push([path.split("/").at(-1) ?? "", asked]);
      return { released: asked.entries };
    }
    return entry !== undefined
      ? { id: entry, name: entry.slice(4), ...others[entry] }
      : path.endsWith("/results")
        ? { data: FOUR }
        : path.endsWith("/release")
          ? {
              ...NO_RESULT,
              releasable: releasable.length,
              releasable_entries: releasable,
              held: held.length,
              held_entries: held,
              results: 4,
            }
          : CLOSED;
  });
  return {
    sent,
    change: (since) => {
      releasable = [...since.releasable];
      held = since.held ?? [];
      ({ others } = since);
    },
  };
}

/**
 * platform/staff-interface/actions#Two results fewer as the release is asked about
 * platform/staff-interface/results#Result held back as another releases it
 */
test("a release counts anew once a colleague has withdrawn one and held back another, names both, and releases the rest", async () => {
  const { sent, change } = answerForFour();
  const { host } = showScreen(
    <ExaminationResults
      id="exm_1"
      scopes={["results:read", "results:release"]}
    />,
  );
  press(await shownButton(host, WORDS.release(4)));
  const dialog = page.getByRole("alertdialog");
  await expect.element(dialog).toBeVisible();
  change({
    releasable: ["ent_Ani", "ent_Dewi"],
    held: ["ent_Citra"],
    others: { ent_Budi: { state: "withdrawn" } },
  });
  settle();
  await dialog.getByRole("button", { name: WORDS.release(4) }).click();

  const anew = dialog.getByRole("button", { name: WORDS.release(2) });
  await expect.element(anew).toBeVisible();
  expect(sent).toEqual([]);
  const asked = dialog.element().textContent;
  expect(asked).toContain(ENGLISH.changedSince);
  expect(asked).toContain(WORDS.releaseTitle(2, CLOSED.title));
  expect(asked).toContain(
    "2 of them are left out: Budi (withdrawn) and Citra (held back since).",
  );
  settle();
  await anew.click();

  await expect
    .poll(() => sent)
    .toEqual([
      ["release", { entries: ["ent_Ani", "ent_Dewi"], unless_held: true }],
    ]);
});

test("a release of some holds back no result that a colleague has released since it was asked about, and names it", async () => {
  const { sent, change } = answerForFour();
  const { host } = showScreen(
    <ExaminationResults
      id="exm_1"
      scopes={["results:read", "results:release"]}
    />,
  );
  press(await shownButton(host, ENGLISH.more));
  await page.getByRole("button", { name: WORDS.releaseSome }).click();
  for (const name of ["Budi", "Dewi"]) {
    await page.getByRole("checkbox", { name: WORDS.choose(name) }).click();
  }
  press(await shownButton(host, WORDS.release(2)));
  const dialog = page.getByRole("alertdialog");
  const confirm = dialog.getByRole("button", { name: WORDS.release(2) });
  await expect.element(confirm).toBeVisible();
  change({
    releasable: ["ent_Ani", "ent_Citra", "ent_Dewi"],
    others: { ent_Budi: { released_at: "2027-02-03T08:00:00Z" } },
  });
  settle();
  await confirm.click();

  await expect
    .poll(() => dialog.element().textContent)
    .toContain("1 cannot be held back any more: Budi (released already).");
  expect(sent).toEqual([]);
  settle();
  await confirm.click();

  await expect
    .poll(() => sent)
    .toEqual([
      ["hold", { entries: ["ent_Dewi"] }],
      ["release", { entries: ["ent_Ani", "ent_Citra"], unless_held: true }],
    ]);
});

test("a release of a result that a colleague holds back as it is sent releases none, says so, and then offers the others", async () => {
  const sent: unknown[] = [];
  answerRequests((path, body) => {
    if (body !== undefined) {
      sent.push(JSON.parse(body));
      return refused(409, "result_held", ["/entries/0"]);
    }
    const left = ["ent_1", "ent_2", "ent_3"].slice(sent.length);
    return path.endsWith("/results")
      ? { data: [CORRECTED] }
      : path.endsWith("/release")
        ? { ...RELEASED, releasable: left.length, releasable_entries: left }
        : CLOSED;
  });
  const { host } = showScreen(
    <ExaminationResults
      id="exm_1"
      scopes={["results:read", "results:release"]}
    />,
  );
  press(await shownButton(host, WORDS.release(3)));
  const dialog = page.getByRole("alertdialog");
  await expect.element(dialog).toBeVisible();
  settle();
  await dialog.getByRole("button", { name: WORDS.release(3) }).click();

  await expect
    .poll(() => host.querySelector("[role=alert]")?.textContent)
    .toBe(WORDS.heldMeanwhile(false));
  expect(sent).toEqual([
    { entries: ["ent_1", "ent_2", "ent_3"], unless_held: true },
  ]);
  await shownButton(host, WORDS.release(2));
});

/** platform/staff-interface/actions#Release confirmed while the platform is slow */
/** platform/staff-interface/actions#Release confirmed while the platform is unavailable */
test("a release says that it reads its counts again once that takes a while, and keeps the reason written where it cannot", async () => {
  const sent: unknown[] = [];
  let reading: (() => unknown) | undefined;
  const names = ["Ani", "Budi"];
  answerRequests((path, body) => {
    if (body !== undefined) {
      sent.push([path, JSON.parse(body)]);
      return { released: ["ent_Ani"] };
    }
    return path.endsWith("/results")
      ? {
          data: names.map((name) => ({
            ...CORRECTED,
            entry: `ent_${name}`,
            name,
            attempts: CORRECTED.attempts.map((attempt) => ({
              ...attempt,
              attempt: `att_${name}`,
            })),
          })),
        }
      : path.endsWith("/release")
        ? (reading?.() ?? {
            ...RELEASED,
            releasable: 2,
            releasable_entries: names.map((name) => `ent_${name}`),
          })
        : CLOSED;
  });
  const { host } = showScreen(
    <ExaminationResults
      id="exm_1"
      scopes={["results:read", "results:release"]}
    />,
  );
  await shownButton(host, WORDS.release(2));
  press(buttonOf(host, ENGLISH.more));
  await page.getByRole("button", { name: WORDS.releaseSome }).click();
  await page.getByRole("checkbox", { name: WORDS.choose("Budi") }).click();
  press(await shownButton(host, WORDS.release(1)));
  const dialog = page.getByRole("alertdialog");
  const reason = dialog.getByRole("textbox");
  await reason.fill("Being looked into");
  settle();
  const confirm = dialog.getByRole("button", { name: WORDS.release(1) });
  const answered = Promise.withResolvers<undefined>();
  reading = () =>
    answered.promise.then(() => refused(503, "temporarily_unavailable"));
  await confirm.click();

  const status = dialog.getByRole("status");
  await expect.element(status).toHaveTextContent(ENGLISH.fetching);
  answered.resolve(undefined);
  await expect.element(dialog.getByRole("alert")).toBeVisible();
  await expect.element(status).toHaveTextContent("");
  await expect.element(reason).toHaveValue("Being looked into");
  expect(sent).toEqual([]);

  reading = undefined;
  await confirm.click();
  await expect
    .poll(() => sent)
    .toEqual([
      [
        "/v1/examinations/exm_1/hold",
        { entries: ["ent_Budi"], reason: "Being looked into" },
      ],
      [
        "/v1/examinations/exm_1/release",
        { entries: ["ent_Ani"], unless_held: true },
      ],
    ]);
});

/** platform/staff-interface/actions#Question corrected while the release is asked about */
/** platform/staff-interface/actions#Incident recorded while the release is asked about */
test.for([
  {
    what: "a question corrected",
    said: `${WORDS.correctedNotUsed}: Red`,
    since: {
      corrected_content: [
        {
          id: "itm_1",
          kind: "item",
          title: "Red",
          annulled: false,
          restored: false,
          was_replaced: false,
        },
      ],
    },
  },
  {
    what: "a key in doubt",
    said: EXAMINATIONS.examinations.keysInDoubt(1),
    since: {
      keys_to_check: [
        {
          number: 1,
          opened: 20,
          right: 2,
          key_doubted: true,
          corrected: false,
        },
      ],
    },
  },
  {
    what: "keys counted anew",
    said: WORDS.keysToCheck.unknown,
    since: { keys_counted: false },
  },
  {
    what: "an incident",
    said: WORDS.releaseConsequences(2, 1),
    since: { releasable_with_incidents: ["ent_1"], not_final: 2 },
  },
  {
    what: "a rank that is not final",
    said: WORDS.releaseBeforeRanks(1),
    since: { to_rank: 1 },
  },
] satisfies readonly {
  readonly what: string;
  readonly said: string;
  readonly since: Partial<ReleaseCounts>;
}[])(
  "a release asked about before $what releases none until that is told",
  async ({ said, since }) => {
    const sent: string[] = [];
    let counts: Partial<ReleaseCounts> = {};
    answerRequests((path, body) => {
      if (body !== undefined) {
        sent.push(path);
        return { released: ["ent_1"] };
      }
      return path.endsWith("/results")
        ? { data: [CORRECTED] }
        : path.endsWith("/release")
          ? {
              ...RELEASED,
              releasable: 1,
              releasable_entries: ["ent_1"],
              to_rank: 0,
              ...counts,
            }
          : {
              ...CLOSED,
              rank: { outcomes: ["SCORE"], shown_to_candidates: true },
            };
    });
    const { host } = showScreen(
      <ExaminationResults
        id="exm_1"
        scopes={["content:read", "results:read", "results:release"]}
      />,
    );
    press(await shownButton(host, WORDS.release(1)));
    const dialog = page.getByRole("alertdialog");
    const confirm = dialog.getByRole("button", { name: WORDS.release(1) });
    await expect.element(confirm).toBeVisible();
    settle();
    expect(dialog.element().textContent).not.toContain(said);
    counts = since;
    await confirm.click();

    await expect
      .poll(() => dialog.element().querySelector("[role=alert]")?.textContent)
      .toBe(ENGLISH.changedSince);
    expect(dialog.element().textContent).toContain(said);
    expect(sent).toEqual([]);
    await confirm.click();
    await expect.poll(() => sent).toEqual(["/v1/examinations/exm_1/release"]);
  },
);

/**
 * What the confirmation of a release says, and where it leads, where the count
 * holds `corrected` and `counts`, and the examination says `of` itself, for a
 * staff member who also has `scopes`.
 */
async function askedBeforeRelease(
  corrected: ReleaseCounts["corrected_content"],
  scopes: readonly Scope[],
  counts: Partial<ReleaseCounts> = {},
  of: Partial<ExaminationInFull> = {},
) {
  answerRequests((path) =>
    path.endsWith("/results")
      ? { data: [CORRECTED] }
      : path.endsWith("/release")
        ? {
            ...RELEASED,
            releasable: 1,
            releasable_entries: ["ent_1"],
            corrected_content: corrected,
            ...counts,
          }
        : { ...CLOSED, ...of },
  );
  const { host, show } = showScreen(
    <ExaminationResults
      id="exm_1"
      scopes={["results:read", "results:release", ...scopes]}
    />,
  );
  press(await shownButton(host, WORDS.release(1)));
  const dialog = page.getByRole("alertdialog");
  await expect.element(dialog).toBeVisible();
  const asked = dialog.element();
  const said = {
    lines: [...asked.querySelectorAll("p:not([role])")].map(
      (line) => line.textContent,
    ),
    links: [...asked.querySelectorAll("a")].map((link) =>
      link.getAttribute("href"),
    ),
  };
  show(null);
  return said;
}

/** platform/staff-interface/results#Release of session B */
/** platform/staff-interface/results#Release of session B by the results role */
/** platform/staff-interface/results#Scoring corrected before the release */
/** platform/staff-interface/results#Corrections that could not be checked */
test("a release says first what was annulled elsewhere and corrected since, or that it is not known", async () => {
  const consequences = WORDS.releaseConsequences(0, 0);
  const later = { restored: false, was_replaced: false } as const;
  const content = (id: string, title: string, annulled = false) =>
    ({ ...later, id, kind: "item", title, annulled }) as const;
  const corrected = [
    content("itm_1", "Kinship", true),
    ...["Tides", "Rivers", "Lakes", "Seas"].map((title) =>
      content(title, title),
    ),
    {
      id: "tst_1",
      kind: "test",
      title: "Tryout SKD",
      annulled: false,
      ...later,
    },
  ] as const;
  expect(await askedBeforeRelease(corrected, ["results:write"])).toEqual({
    lines: [
      `${WORDS.annulledElsewhere}: Kinship`,
      `${WORDS.correctedNotUsed}: Tides; Rivers; Lakes; …`,
      WORDS.scoringCorrected,
      WORDS.lookAtCorrected,
      consequences,
    ],
    links: ["/examinations/exm_1/results/rescoring"],
  });
  // Whoever reads no content is told the title of the annulled one alone.
  const partlyTitled = [
    content("itm_1", "Kinship", true),
    { ...later, id: "itm_2", kind: "item", annulled: false },
  ] as const;
  expect(await askedBeforeRelease(partlyTitled, [])).toEqual({
    lines: [
      `${WORDS.annulledElsewhere}: Kinship`,
      "1 question corrected since this examination, but not used here.",
      WORDS.askAboutCorrected,
      consequences,
    ],
    links: [],
  });
  expect(await askedBeforeRelease([], [])).toEqual({
    lines: [consequences],
    links: [],
  });
  expect(await askedBeforeRelease(undefined, [])).toEqual({
    lines: [WORDS.correctedUnchecked, consequences],
    links: [],
  });
});

/** platform/staff-interface/results#Question put back before the release */
test("a release does not call a version corrected that is an earlier one again", async () => {
  const consequences = WORDS.releaseConsequences(0, 0);
  const replaced = { restored: true, was_replaced: true } as const;
  const putBack = { ...replaced, annulled: false } as const;
  const question = { ...putBack, id: "itm_1", kind: "item" } as const;
  const { lines, links } = await askedBeforeRelease(
    [
      { ...question, title: "Rivers", was_replaced: false },
      { ...question, title: "Tides" },
      { ...putBack, id: "tst_1", kind: "test", title: "Tryout SKD" },
    ],
    ["results:write"],
  );
  expect(lines).toEqual([
    `${WORDS.putBackNotUsed}: Rivers`,
    "Put back since to a version that a rescoring here replaced: Tides",
    WORDS.scoringPutBack,
    WORDS.lookAtCorrected,
    consequences,
  ]);
  expect(links).toEqual(["/examinations/exm_1/results/rescoring"]);
  expect((await askedBeforeRelease([question], [])).lines).toEqual([
    "1 question put back to an earlier version since this examination, but not used here.",
    WORDS.askAboutCorrected,
    consequences,
  ]);
});

/** platform/staff-interface/results#Release within the first seconds */
/** platform/staff-interface/results#Release with a key in doubt */
test("a release says that the keys are not checked yet, or how many are in doubt", async () => {
  const consequences = WORDS.releaseConsequences(0, 0);
  const counting = await askedBeforeRelease(
    [],
    [],
    { keys_counted: false },
    { counting_right_answers: true },
  );
  expect(counting.lines).toEqual([WORDS.keysToCheck.unknown, consequences]);

  const counted = { opened: 40, right: 2, corrected: false };
  const inDoubt = [1, 2].map((number) => ({
    ...counted,
    number,
    key_doubted: true,
  }));
  const listed = {
    keys_to_check: [...inDoubt, { ...counted, number: 3, key_doubted: false }],
  };
  const said = ["The keys of 2 questions may be wrong.", consequences];
  const read = await askedBeforeRelease([], ["content:read"], listed);
  expect(read.lines).toEqual(said);
});

/** platform/staff-interface/results#Candidate under investigation held back */
test("a release of some begins with everyone, says of whom something was written down, and holds back who is unticked", async () => {
  const [attempt] = CORRECTED.attempts;
  const entries = ["Ani", "Budi", "Citra"].map((name) => ({
    ...CORRECTED,
    entry: `ent_${name}`,
    name,
    attempts: [{ ...attempt, attempt: `att_${name}` }],
  }));
  const sent: unknown[] = [];
  answerRequests((path, body) => {
    if (body !== undefined) {
      sent.push([path, JSON.parse(body)]);
      return { released: ["ent_Ani", "ent_Citra"] };
    }
    return path.endsWith("/results")
      ? { data: entries }
      : path.endsWith("/release")
        ? {
            ...RELEASED,
            releasable: 3,
            releasable_entries: entries.map(({ entry }) => entry),
            releasable_with_incidents: ["ent_Budi"],
            released: 0,
            results: 3,
          }
        : CLOSED;
  });
  const { host } = showScreen(
    <ExaminationResults
      id="exm_1"
      scopes={["results:read", "results:release"]}
    />,
  );
  await expect.poll(() => host.textContent).toContain(WORDS.hasIncident);
  const noted = [...host.querySelectorAll("li")].filter((row) =>
    row.textContent.includes(WORDS.hasIncident),
  );
  expect(noted.map((row) => row.querySelector("a")?.textContent)).toEqual([
    "Budi",
  ]);
  const asked = () => document.querySelector("[role=alertdialog]")?.textContent;
  press(await shownButton(host, WORDS.release(3)));
  await expect.poll(asked).toContain(WORDS.releaseConsequences(0, 1));
  await userEvent.keyboard("{Escape}");

  press(buttonOf(host, ENGLISH.more));
  await page.getByRole("button", { name: WORDS.releaseSome }).click();
  await page.getByRole("checkbox", { name: WORDS.choose("Budi") }).click();
  press(await shownButton(host, WORDS.release(2)));
  await expect.poll(asked).toContain(WORDS.releaseConsequences(0, 0));
  expect(asked()).toContain(WORDS.holdConsequences(1));
  await page
    .getByRole("textbox", { name: EXAMINATIONS.withdrawals.reason })
    .fill("Being looked into");
  settle();
  await page
    .getByRole("alertdialog")
    .getByRole("button", { name: WORDS.release(2) })
    .click();
  await expect
    .poll(() => sent)
    .toEqual([
      [
        "/v1/examinations/exm_1/hold",
        { entries: ["ent_Budi"], reason: "Being looked into" },
      ],
      [
        "/v1/examinations/exm_1/release",
        { entries: ["ent_Ani", "ent_Citra"], unless_held: true },
      ],
    ]);
});

test("a release of some releases none where whoever is unticked was released since", async () => {
  const names = ["Ani", "Budi"];
  const sent: string[] = [];
  answerRequests((path, body) => {
    if (body !== undefined) {
      sent.push(path);
      return refused(409, "results_released");
    }
    return path.endsWith("/results")
      ? {
          data: names.map((name) => ({
            ...CORRECTED,
            entry: `ent_${name}`,
            name,
            attempts: CORRECTED.attempts.map((attempt) => ({
              ...attempt,
              attempt: `att_${name}`,
            })),
          })),
        }
      : path.endsWith("/release")
        ? {
            ...RELEASED,
            releasable: 2,
            releasable_entries: names.map((name) => `ent_${name}`),
          }
        : CLOSED;
  });
  const { host } = showScreen(
    <ExaminationResults
      id="exm_1"
      scopes={["results:read", "results:release"]}
    />,
  );
  await shownButton(host, WORDS.release(2));
  press(buttonOf(host, ENGLISH.more));
  await page.getByRole("button", { name: WORDS.releaseSome }).click();
  await page.getByRole("checkbox", { name: WORDS.choose("Budi") }).click();
  press(await shownButton(host, WORDS.release(1)));
  const dialog = page.getByRole("alertdialog");
  await expect.element(dialog).toBeVisible();
  settle();
  await dialog.getByRole("button", { name: WORDS.release(1) }).click();

  await expect
    .poll(() => host.querySelector("[role=alert]")?.textContent)
    .toBe(WORDS.heldMeanwhile(false));
  expect(sent).toEqual(["/v1/examinations/exm_1/hold"]);
});

/**
 * platform/staff-interface/results#Colleague opens the results after a partial release
 * platform/staff-interface/results#Held back result released
 */
test("a result held back says by whom and why, is not offered, and is released once it is ticked", async () => {
  const [attempt] = CORRECTED.attempts;
  const hold = {
    held_at: "2027-02-10T04:12:00Z",
    held_by: "stf_tuti",
    reason: "Being looked into",
  };
  const entries = ["Ani", "Budi", "Citra"].map((name) => ({
    ...CORRECTED,
    entry: `ent_${name}`,
    name,
    attempts: [{ ...attempt, attempt: `att_${name}` }],
    ...(name === "Ani"
      ? { released_at: "2027-02-10T04:13:00Z", hold }
      : { released_at: undefined, hold }),
  }));
  const sent: unknown[] = [];
  answerRequests((path, body) => {
    if (body !== undefined) {
      sent.push(JSON.parse(body));
      return { released: ["ent_Budi"] };
    }
    return path.endsWith("/results")
      ? { data: entries }
      : path.endsWith("/release")
        ? {
            ...RELEASED,
            held: 2,
            held_entries: ["ent_Budi", "ent_Citra"],
            released: 1,
            results: 3,
          }
        : CLOSED;
  });
  const { host } = showScreen(
    <ExaminationResults
      id="exm_1"
      scopes={["results:read", "results:release"]}
    />,
  );

  await expect.poll(() => host.textContent).toContain(WORDS.heldCount(2));
  const saidOf = (name: string) =>
    [...host.querySelectorAll("li")].find((row) =>
      row.querySelector("a")?.textContent.includes(name),
    )?.textContent;
  await expect.poll(() => saidOf("Budi")).toContain("Being looked into");
  expect(saidOf("Budi")).toContain(ENGLISH.actors.colleague);
  // The release has ended the hold.
  expect(saidOf("Ani")).not.toContain("Being looked into");
  expect(host.textContent).not.toContain(WORDS.readyCount(2));
  const offered = page.getByRole("button", { name: /^Release \d/u });
  await expect.element(offered).not.toBeInTheDocument();

  press(buttonOf(host, ENGLISH.more));
  await page.getByRole("button", { name: WORDS.releaseSome }).click();
  const box = page.getByRole("checkbox", { name: WORDS.choose("Budi") });
  await expect.element(box).not.toBeChecked();
  await page.getByRole("button", { name: WORDS.chooseEveryone }).click();
  await shownButton(host, WORDS.release(2));
  await page.getByRole("button", { name: WORDS.chooseNobody }).click();
  await box.click();
  press(await shownButton(host, WORDS.release(1)));
  const dialog = page.getByRole("alertdialog");
  await expect
    .poll(() => dialog.element().textContent)
    .toContain(WORDS.releasesHeld(1));
  expect(dialog.getByRole("textbox").elements()).toEqual([]);
  settle();
  await dialog.getByRole("button", { name: WORDS.release(1) }).click();

  await expect.poll(() => sent).toEqual([{ entries: ["ent_Budi"] }]);
});

/** platform/staff-interface/results#Release cut off half-way */
test("a release of some that is cut off half-way says for how many it was done, and is repeated for the rest of them, and never for the one held back", async () => {
  const entries = Array.from({ length: 1_002 }, (_, at) => `ent_${String(at)}`);
  const [heldBack = "", ...others] = entries;
  let released: string[] = [];
  let held: string[] = [];
  const asked: string[][] = [];
  answerRequests((path, body) => {
    if (body !== undefined) {
      const { entries: part } = JSON.parse(body) as { entries: string[] };
      if (path.endsWith("/hold")) {
        held = [...held, ...part];
        return { entries: part };
      }
      asked.push(part);
      if (asked.length === 2) {
        return refused(503, "temporarily_unavailable");
      }
      released = [...released, ...part];
      return { released: part };
    }
    const left = entries.filter(
      (entry) => !released.includes(entry) && !held.includes(entry),
    );
    return path.endsWith("/results")
      ? { data: [{ ...CORRECTED, entry: heldBack }] }
      : path.endsWith("/release")
        ? {
            ...RELEASED,
            releasable: left.length,
            releasable_entries: left,
            held: held.length,
            held_entries: held,
            released: released.length,
            results: entries.length,
          }
        : CLOSED;
  });
  const { host } = showScreen(
    <Toasts>
      <ExaminationResults
        id="exm_1"
        scopes={["results:read", "results:release"]}
      />
    </Toasts>,
  );
  const release = async (count: number) => {
    press(await shownButton(host, WORDS.release(count)));
    const dialog = page.getByRole("alertdialog");
    await expect.element(dialog).toBeVisible();
    settle();
    await dialog.getByRole("button", { name: WORDS.release(count) }).click();
  };
  press(await shownButton(host, ENGLISH.more));
  await page.getByRole("button", { name: WORDS.releaseSome }).click();
  const choice = page.getByRole("checkbox");
  await choice.click();
  await release(others.length);
  await expect.poll(() => asked).toHaveLength(2);
  await expect
    .poll(() => host.querySelector(".staff-toast")?.textContent)
    .toBe("1 result held back. 1,000 results released.");

  await release(1);

  await expect.poll(() => asked).toHaveLength(3);
  expect(asked).toEqual([
    others.slice(0, 1_000),
    others.slice(1_000),
    others.slice(1_000),
  ]);
  // Once all of them are released, whoever is held back is offered no more.
  await expect.element(choice).not.toBeInTheDocument();
  expect(held).toEqual([heldBack]);
  const offered = page.getByRole("button", { name: /^Release \d/u });
  await expect.element(offered).not.toBeInTheDocument();
});

test("a release refused after its first thousand says that not all are released, and how many are", async () => {
  const entries = Array.from({ length: 1_001 }, (_, at) => `ent_${String(at)}`);
  const second = Promise.withResolvers<Response>();
  let asked = 0;
  answerRequests((path, body) => {
    if (body !== undefined) {
      asked += 1;
      return asked === 1
        ? { released: entries.slice(0, 1_000) }
        : second.promise;
    }
    return path.endsWith("/results")
      ? { data: [CORRECTED] }
      : path.endsWith("/release")
        ? { ...NO_RESULT, releasable: 1_001, releasable_entries: entries }
        : CLOSED;
  });
  const { host } = showScreen(
    <Toasts>
      <ExaminationResults
        id="exm_1"
        scopes={["results:read", "results:release"]}
      />
    </Toasts>,
  );
  press(await shownButton(host, WORDS.release(1_001)));
  const dialog = page.getByRole("alertdialog");
  await expect.element(dialog).toBeVisible();
  settle();
  await dialog.getByRole("button", { name: WORDS.release(1_001) }).click();
  const said = () => host.querySelector(".staff-toast")?.textContent;
  await expect.poll(said).toBe(WORDS.releasedNow(1_000));
  second.resolve(refused(409, "result_held", ["/entries/0"]));

  await expect
    .poll(() => host.querySelector("[role=alert]")?.textContent)
    .toBe(WORDS.heldMeanwhile(true));
  await expect.poll(said).toBe(WORDS.releasedNow(1_000));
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
        ? RELEASED
        : path.startsWith("/v1/attempts/")
          ? {
              ...attempt,
              ...RESULT,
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
    outcomes: [],
    parts: [{ sections: [{ identifier: "S1", title: "Planets" }] }],
  });
  await expect.poll(() => said()?.textContent).toBe(WORDS.cutShort("Planets"));
  expect(said()?.checkVisibility({ visibilityProperty: true })).toBe(true);
  const named = resultFor(["results:read"]);
  await expect.poll(() => named.textContent).toContain(WORDS.cutShort("S1"));
});

test("an attempt that is still written is said to be, and leads to no result", async () => {
  answerRequests((path) =>
    path.includes("/results")
      ? {
          data: [
            {
              ...CORRECTED,
              attempts: CORRECTED.attempts.map((attempt) => ({
                ...attempt,
                status: "in_progress",
                completed_at: null,
              })),
            },
          ],
        }
      : path.endsWith("/release")
        ? RELEASED
        : CLOSED,
  );
  const { host } = showScreen(
    <ExaminationResults id="exm_1" scopes={["results:read"]} />,
  );
  await expect
    .poll(() => host.textContent)
    .toContain(WORDS.statuses.in_progress);
  expect(host.querySelector('a[href$="/results/att_1"]')).toBeNull();
});

/**
 * platform/staff-interface/results#Results that kept a score
 * platform/staff-interface/results#Rescoring that left a score
 * platform/staff-interface/results#Rescoring with a version that shows other numbers
 */
test("a score a rescoring left is counted, found, and explained with its question, which it leads to", async () => {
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
    opened: true,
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
        ? { ...RELEASED, released: 2, results: 2, not_rescored: 1 }
        : path.startsWith("/v1/attempts/")
          ? {
              ...left.attempts[0],
              ...RESULT,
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
                { ...question, key: "I3", number: 3, item: "itm_3" },
                {
                  ...question,
                  key: "I4",
                  number: 4,
                  item: "itm_4",
                  not_rescored: { version: 2, reason: "answer_unreadable" },
                },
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
    "answer_unreadable",
  ] as const;
  const questionsFor = async (scopes: readonly Scope[]) => {
    const { host: result } = showScreen(
      <AttemptResult examination="exm_1" id="att_1" scopes={scopes} />,
    );
    const rows = () => [...result.querySelectorAll("details.staff-setting")];
    await expect.poll(rows).toHaveLength(4);
    expect(
      rows().map((row) => row.textContent.includes(WORDS.isNotRescored)),
    ).toEqual([true, true, false, true]);
    for (const row of rows()) {
      row.querySelector("summary")?.click();
    }
    const said = () =>
      [...result.querySelectorAll("details.staff-setting[open]")].map(
        (section) => ({
          why: reasons.filter((reason) =>
            section.textContent.includes(WORDS.notRescored[reason](2)),
          ),
          remedy: reasons.filter((reason) =>
            section.textContent.includes(WORDS.notRescoredRemedies[reason]),
          ),
          question: section
            .querySelector(".staff-actions a")
            ?.getAttribute("href"),
        }),
      );
    const { trace } = WORDS;
    await expect
      .poll(() => rows().filter((row) => row.textContent.includes(trace)))
      .toHaveLength(4);
    return said();
  };
  const scored = { why: [], remedy: [], question: undefined };
  expect(await questionsFor(["results:read", "results:write"])).toEqual([
    {
      why: ["tried_more_than_once"],
      remedy: ["tried_more_than_once"],
      question: "/item-bank/itm_1",
    },
    {
      why: ["shown_otherwise"],
      remedy: ["shown_otherwise"],
      question: "/item-bank/itm_2",
    },
    scored,
    {
      why: ["answer_unreadable"],
      remedy: ["answer_unreadable"],
      question: "/item-bank/itm_4",
    },
  ]);
  expect(await questionsFor(["results:read"])).toEqual([
    { why: ["tried_more_than_once"], remedy: [], question: undefined },
    { why: ["shown_otherwise"], remedy: [], question: undefined },
    scored,
    { why: ["answer_unreadable"], remedy: [], question: undefined },
  ]);
});

/** platform/staff-interface/loading#Result of many questions opened */
test("a question of a result is asked for once it is opened", async () => {
  const questions = Array.from({ length: 40 }, (_, index) => ({
    key: `I${String(index + 1)}`,
    number: index + 1,
    item: `itm_${String(index + 1)}`,
    title: "Red planet",
    version: 1,
    opened: true,
    outcomes: {},
    duration: 40,
  }));
  const asked = answerRequests((path) =>
    path.includes("/items/")
      ? { title: "Red planet", stimuli: [], responses: {}, outcomes: [] }
      : { ...CORRECTED.attempts[0], ...RESULT, items: questions },
  );
  const { host } = showScreen(
    <AttemptResult
      examination="exm_1"
      id="att_1"
      scopes={["results:read", "content:read"]}
    />,
  );
  const ofQuestions = () => asked().filter((path) => path.includes("/items/"));
  await expect.poll(() => host.querySelectorAll("summary")).toHaveLength(40);
  expect(ofQuestions()).toEqual([]);

  [...host.querySelectorAll("summary")].at(-1)?.click();
  await expect
    .poll(ofQuestions)
    .toEqual(["/v1/attempts/att_1/result/items/I40"]);
});

/** A question of a result, worth 5 points, whose right answer is C. */
const question = (number: number, given: object) => ({
  key: `I${String(number)}`,
  number,
  item: `itm_${String(number)}`,
  title: "Red planet",
  version: 1,
  opened: true,
  maximum: 5,
  outcomes: { SCORE: { base: { float: 0 } } },
  duration: 40,
  correct: false,
  annulled: false,
  chosen_labels: [],
  correct_labels: ["C"],
  responses: { RESPONSE: { base: null } },
  correct_responses: { RESPONSE: { base: { identifier: "Mars" } } },
  ...given,
});

/** The page of the result `result` of an attempt, for `scopes`. */
function resultShown(
  result: object,
  scopes: readonly Scope[],
  examination: object = CLOSED,
): HTMLElement {
  answerRequests((path) =>
    path.startsWith("/v1/attempts/")
      ? { ...CORRECTED.attempts[0], ...RESULT, ...result }
      : examination,
  );
  return showScreen(
    <AttemptResult examination="exm_1" id="att_1" scopes={scopes} />,
  ).host;
}

/** platform/staff-interface/results#Result of an attempt that does not count */
test("a result says which attempt it is of, and leads to the one that the rank goes by", async () => {
  const other = { attempt: "att_2", number: 2, ranked: true };
  const of = (attempts: readonly object[]) =>
    resultShown({ attempts }, ["results:read"]);

  const first = of([...RESULT.attempts, other]);
  await expect
    .poll(() => first.textContent)
    .toContain(`${RESULT.reference}, ${WORDS.attemptNumber(1)}`);
  expect(first.textContent).toContain(
    `${WORDS.otherAttempts} ${WORDS.attemptNumber(2)} (${WORDS.isRankedBy})`,
  );
  expect(
    first.querySelector('a[href="/examinations/exm_1/results/att_2"]'),
  ).not.toBeNull();

  const only = of(RESULT.attempts);
  await expect.poll(() => only.textContent).toContain(RESULT.reference);
  expect(only.textContent).not.toContain(WORDS.attemptNumber(1));
  expect(only.textContent).not.toContain(WORDS.otherAttempts);
});

/** platform/staff-interface/results#Result whose candidate has not chosen */
test("a result that its candidate can still cancel says so", async () => {
  const shown = (cancellable: boolean) =>
    resultShown({ cancellable, released_at: undefined }, ["results:read"]);

  const open = shown(true);
  await expect
    .poll(() => open.textContent)
    .toContain(`${WORDS.notReleased} ${WORDS.cancellable}`);

  const kept = shown(false);
  await expect.poll(() => kept.textContent).toContain(WORDS.notReleased);
  expect(kept.textContent).not.toContain(WORDS.cancellable);
});

/** platform/staff-interface/results#Results that can still be cancelled */
test.each([
  ["published", WORDS.finalCount(1)],
  ["closed", WORDS.readyCount(1)],
])(
  "the results of an examination that is %s and lets candidates cancel theirs count them as what they are",
  async (state, said) => {
    answerRequests((path) =>
      path.endsWith("/results")
        ? { data: [CORRECTED] }
        : path.endsWith("/release")
          ? { ...RELEASED, releasable_entries: ["ent_1"], released: 0 }
          : { ...CLOSED, state, candidates_may_cancel: true },
    );
    const { host } = showScreen(
      <ExaminationResults id="exm_1" scopes={["results:read"]} />,
    );

    await expect.poll(() => host.textContent).toContain(said);
    for (const other of [WORDS.finalCount(1), WORDS.readyCount(1)]) {
      expect(host.textContent.includes(other)).toBe(other === said);
    }
  },
);

/** What each row of the questions of `host` says after its name. */
const answersSaid = (host: HTMLElement) =>
  [...host.querySelectorAll(".staff-setting")].map((row) =>
    [row.querySelector("summary") ?? row]
      .map(({ textContent }) => textContent)
      .join(),
  );

/**
 * platform/staff-interface/results#Points that add up
 * platform/staff-interface/results#Pairs that a candidate left out
 * platform/staff-interface/results#Results role before the close
 */
test("a result says of each question the answer, the right one, and the points, of one never opened too", async () => {
  const typed = (response: string) => ({
    RESPONSE: { base: { string: response } },
  });
  const items = [
    question(1, {
      correct: true,
      chosen_labels: ["C"],
      outcomes: { SCORE: { base: { float: 5 } } },
    }),
    question(2, { chosen_labels: ["B"] }),
    question(3, {}),
    question(4, {
      chosen_labels: undefined,
      correct_labels: undefined,
      responses: typed("Venus"),
      correct_responses: typed("Mars"),
    }),
    question(5, {
      chosen_labels: undefined,
      correct_labels: undefined,
      correct: true,
      correct_responses: { RESPONSE: { list: { pair: [["A", "B"]] } } },
      outcomes: { SCORE: { base: { float: 5 } } },
    }),
    question(6, {
      opened: false,
      outcomes: {},
      responses: undefined,
      correct_responses: undefined,
      chosen_labels: undefined,
      correct_labels: undefined,
    }),
    question(7, {
      chosen_labels: undefined,
      correct_labels: undefined,
      responses: { RESPONSE: { list: null } },
      correct_responses: { RESPONSE: { list: { pair: [["A", "B"]] } } },
    }),
    question(8, {
      chosen_labels: ["It doubles"],
      correct_labels: ["Halves", "It stays"],
    }),
  ];
  const host = resultShown({ items }, ["results:read", "results:release"]);

  await expect
    .poll(() => answersSaid(host))
    .toEqual([
      "Question 1 Answered C, right. 5 of 5",
      "Question 2 Answered B. C is right. 0 of 5",
      "Question 3 Not answered. C is right. 0 of 5",
      "Question 4 Answered Venus. Mars is right. 0 of 5",
      "Question 5 Right. 5 of 5",
      "Question 6 Never opened. 0 of 5",
      "Question 7 Not answered. 0 of 5",
      "Question 8 Answered “It doubles”. Halves and “It stays” are right. 0 of 5",
    ]);
  expect(host.textContent).toContain(
    "2 of 8 right. 1 was never opened, worth 5 points.",
  );
  expect(host.textContent).not.toContain(WORDS.answersAfterClose);

  const before = resultShown(
    {
      items: items.map(({ key, number, item, version, opened, ...rest }) => ({
        key,
        number,
        item,
        version,
        opened,
        maximum: rest.maximum,
        correct: rest.correct,
        outcomes: rest.outcomes,
        duration: 40,
      })),
    },
    ["results:read", "results:release"],
  );
  await expect
    .poll(() => answersSaid(before).slice(0, 2))
    .toEqual(["Question 1 Right. 5 of 5", "Question 2 Not right. 0 of 5"]);
  expect(before.textContent).toContain(WORDS.answersAfterClose);
});

/** platform/staff-interface/results#Annulled question in a result */
test("an annulled question has all of its points in a result, and is neither right nor wrong", async () => {
  const annulled = { correct: undefined, annulled: true };
  const five = { SCORE: { base: { float: 5 } } };
  const items = [
    question(1, { correct: true, chosen_labels: ["C"], outcomes: five }),
    question(2, { ...annulled, chosen_labels: ["B"], outcomes: five }),
    question(3, { ...annulled, opened: false, outcomes: {} }),
  ];
  const host = resultShown({ items }, ["results:read", "results:release"]);

  await expect
    .poll(() => answersSaid(host))
    .toEqual([
      "Question 1 Answered C, right. 5 of 5",
      "Question 2 Annulled: everyone got its points. 5 of 5",
      "Question 3 Annulled: everyone got its points. 5 of 5",
    ]);
  expect(host.textContent).toContain("1 of 1 right.");
  expect(host.textContent).not.toContain(WORDS.neverOpenedCount(1, 0));
});

/** platform/staff-interface/results#Report that a candidate holds */
test("a result saves the score report its candidate holds, printed as the page is, and none where they hold none", async () => {
  const label = "Unduh laporan skor";
  const saved: string[] = [];
  const followed = vi
    .spyOn(HTMLAnchorElement.prototype, "click")
    .mockImplementation(function (this: HTMLAnchorElement) {
      saved.push(this.download);
    });
  onTestFinished(() => followed.mockRestore());
  const asked: unknown[] = [];
  answerRequests((path, body) => {
    if (path !== "/v1/reports/7K3M9QX2T4HW8RNC/document") {
      return path.startsWith("/v1/attempts/")
        ? {
            ...CORRECTED.attempts[0],
            ...RESULT,
            report_number: "7K3M9QX2T4HW8RNC",
          }
        : CLOSED;
    }
    asked.push(JSON.parse(body ?? ""));
    return new Response("%PDF-");
  });
  const { host } = showScreen(
    <LocaleContext value={{ language: "id", strings: INDONESIAN }}>
      <AttemptResult examination="exm_1" id="att_1" scopes={["results:read"]} />
    </LocaleContext>,
  );

  (await shownButton(host, label)).click();

  await expect.poll(() => saved).toEqual(["7K3M9QX2T4HW8RNC.pdf"]);
  expect(asked).toEqual([{ language: "id", time_zone: localTimeZone() }]);

  const without = resultShown({}, ["results:read"]);
  await expect.poll(() => without.textContent).toContain(CORRECTED.reference);
  expect(without.textContent).not.toContain(WORDS.downloadReport);
});

/** platform/staff-interface/results#Result of a test without labels for the results role */
test("the scores of a whole test without a label are called what they are, also to whoever reads no test", async () => {
  const host = resultShown(
    {
      candidate_outcomes: [
        { identifier: "SCORE", value: { base: { float: 74 } } },
        { identifier: "PASS", value: { base: { boolean: true } } },
      ],
    },
    ["results:read"],
  );

  await expect
    .poll(() =>
      [...host.querySelectorAll(".provatia-row")]
        .slice(0, 2)
        .map(({ textContent }) => textContent),
    )
    .toEqual(["Total74", "PassedYes"]);
});

/** platform/staff-interface/results#Candidate who asks what they scored */
test("a result says first what its candidate reads, and changes a score from outside the test beside it", async () => {
  const float = (value: number) => ({ base: { float: value } });
  const result = {
    released_at: "2027-01-18T03:00:00Z",
    candidate_outcomes: [
      {
        identifier: "SKB",
        label: "Nilai SKB",
        value: float(360),
        maximum: 500,
      },
      {
        identifier: "SKD",
        label: "Nilai SKD",
        value: float(450),
        maximum: 550,
      },
      {
        identifier: "PASS",
        label: "Lulus",
        value: { base: { boolean: false } },
      },
      { identifier: "FINAL", label: "Nilai akhir", maximum: 100 },
    ],
    outcomes: [
      { identifier: "SKB", value: float(360), maximum: 500 },
      { identifier: "SKD", value: float(450), maximum: 550 },
      { identifier: "RAW", value: float(72) },
    ],
    engine_outcomes: [
      {
        identifier: "SKD",
        label: "Nilai SKD",
        number_type: "float",
        minimum: 0,
        maximum: 550,
        awaited: false,
        outdated: false,
      },
    ],
    rank: {
      attempt: "att_1",
      rank: 12,
      ranked: 500,
      final: true,
      to_rank: 0,
    },
  };
  const ranked = (shown: boolean) => ({
    ...CLOSED,
    candidates_read: "score",
    rank: { outcomes: ["FINAL"], shown_to_candidates: shown },
  });
  const linesOf = (host: HTMLElement) =>
    [...host.querySelectorAll("section")]
      .slice(0, 1)
      .flatMap((section) => [
        section.querySelector("h2")?.textContent,
        ...[...section.querySelectorAll(".provatia-row")].map((row) =>
          [
            row.querySelector(".provatia-row-title"),
            row.querySelector(".provatia-row-value"),
          ]
            .map((part) => part?.textContent)
            .join(": "),
        ),
      ]);
  const scores = [
    "Nilai SKB: 360 of 500",
    "Nilai SKD: 450 of 550",
    "Lulus: No",
    "Nilai akhir: Waits for a score",
  ];
  const everything: readonly Scope[] = [
    "results:read",
    "results:write",
    "examinations:read",
  ];

  const host = resultShown(result, everything, ranked(true));

  await expect
    .poll(() => linesOf(host))
    .toEqual([WORDS.candidateReads, ...scores, "Rank: 12 of 500"]);
  const others = [...host.querySelectorAll("section")].at(-1);
  expect(others?.textContent).toBe(`${WORDS.otherScores}RAW72`);
  buttonOf(host, WORDS.engine.changeOf("Nilai SKD")).click();
  const dialog = () => document.querySelector("dialog");
  await expect.poll(() => dialog()?.textContent).toContain(WORDS.reason);
  buttonOf(document.body, ENGLISH.cancel).click();
  await expect.poll(dialog).toBeNull();

  const without = resultShown(
    result,
    ["results:read", "examinations:read"],
    ranked(false),
  );
  await expect
    .poll(() => linesOf(without))
    .toEqual([WORDS.candidateReads, ...scores]);
  expect(without.textContent).not.toContain(WORDS.engine.change);
  expect([...without.querySelectorAll("section")].at(-1)?.textContent).toBe(
    `${WORDS.otherScores}RAW72${WORDS.rank}12 of 500`,
  );
});

/**
 * platform/staff-interface/results#Results before the last mark
 * platform/staff-interface/results#Place that a correction changed
 */
test("a rank is the one so far until the last result is there, and one that changed says when, in the list and beside the result", async () => {
  const changed = "2027-02-05T08:00:00Z";
  const soFar = { ...CORRECTED.rank, final: false, to_rank: 1 };
  const moved = {
    ...CORRECTED.rank,
    rank: 2,
    final: true,
    to_rank: 0,
    cut: { entries_within: 1, within: false, eligible: false },
    changed_at: changed,
  };
  const at = shownMoment(changed, "en");
  const listed = (rank: object) => {
    answerRequests((path) =>
      path.endsWith("/results")
        ? { data: [{ ...CORRECTED, rank }] }
        : path.endsWith("/release")
          ? RELEASED
          : CLOSED,
    );
    const screen = showScreen(
      <ExaminationResults id="exm_1" scopes={["results:read"]} />,
    );
    return () => screen.host.querySelector(".provatia-row p")?.textContent;
  };
  const opened = (rank: object) => {
    const result = { ...CORRECTED.attempts[0], ...RESULT, rank };
    const host = resultShown(result, ["results:read", "examinations:read"], {
      ...CLOSED,
      candidates_read: "score",
      rank: { outcomes: ["SCORE"], shown_to_candidates: true },
    });
    return () => host.textContent;
  };

  await expect.poll(listed(soFar)).toMatch(/, rank 1 of 2 so far$/);
  await expect
    .poll(listed(moved))
    .toMatch(
      new RegExp(
        `, rank 2 of 2, outside the cut, which holds 1 entry, does not count for the cut, rank or cut changed ${at}$`,
      ),
    );
  await expect
    .poll(opened(soFar))
    .toContain("This is the rank so far: 1 result is still to be ranked.");
  await expect
    .poll(opened(moved))
    .toContain(
      `Their rank, or whether they are within the cut, changed ${at}.`,
    );
  await expect
    .poll(opened({ ...moved, cut: undefined }))
    .toContain(`Their place among those ranked changed ${at}.`);
});

/**
 * platform/staff-interface/results#Candidate who asks about the cut
 * platform/staff-interface/results#Candidate outside the cut at any rank
 */
test("the rank of a result stands with the rule of its cut, as its candidate reads it, once it is final", async () => {
  const opened = async (rank: object) => {
    const result = {
      ...CORRECTED.attempts[0],
      ...RESULT,
      rank: { ...CORRECTED.rank, ...rank },
    };
    const host = resultShown(result, ["results:read", "examinations:read"], {
      ...CLOSED,
      candidates_read: "score",
      rank: {
        outcomes: ["SCORE"],
        shown_to_candidates: true,
        cut: {
          places: 5,
          multiple: 2,
          label: "2 × 5 posts",
          eligible: "PASS",
        },
      },
    });
    await expect.poll(() => host.textContent).toContain(WORDS.candidateReads);
    return [...host.querySelectorAll(".provatia-row-note")].map(
      ({ textContent }) => textContent,
    );
  };
  const final = { final: true, to_rank: 0 };
  const cut = (within: boolean, eligible = true) => ({
    entries_within: 11,
    within,
    eligible,
  });

  expect(await opened({ ...final, cut: cut(true) })).toContain(
    "Within the cut: 2 × 5 posts",
  );
  const outside = await opened({ ...final, cut: cut(false) });
  expect(outside).toContain("Outside the cut: 2 × 5 posts");
  expect(outside.join()).not.toContain("It counts only");
  expect(
    (await opened({ ...final, cut: cut(false, false) })).join(" "),
  ).toMatch(/It counts only results for which “.+” is true/);
  expect(await opened({ final: false, to_rank: 1 })).toContain(
    WORDS.rankAwaits(1),
  );
  expect(await opened(final)).not.toContain("");
});

/** platform/staff-interface/results#Release while an essay awaits a mark */
test("the confirmation of a release says that the ranks are not final, while a result that candidates are ranked with is awaited", async () => {
  const asked = async (toRank: number, isShown: boolean) => {
    const sent: string[] = [];
    answerRequests((path, body) => {
      if (body !== undefined) {
        sent.push(path);
      }
      return path.endsWith("/results")
        ? { data: [{ ...CORRECTED, released_at: undefined }] }
        : path.endsWith("/release")
          ? {
              ...NO_RESULT,
              releasable: 1,
              releasable_entries: [CORRECTED.entry],
              not_final: 1,
              results: 2,
              to_rank: toRank,
            }
          : {
              ...CLOSED,
              rank: { outcomes: ["SCORE"], shown_to_candidates: isShown },
            };
    });
    const { host } = showScreen(
      <ExaminationResults
        id="exm_1"
        scopes={["results:read", "results:release", "examinations:read"]}
      />,
    );
    (await shownButton(host, WORDS.release(1))).click();
    const dialog = () => document.querySelector("dialog");
    await expect
      .poll(() => dialog()?.textContent)
      .toContain(WORDS.releaseConsequences(1, 0));
    const said = dialog()?.textContent;
    expect(sent).toEqual([]);
    buttonOf(document.body, ENGLISH.cancel).click();
    await expect.poll(dialog).toBeNull();
    return said;
  };
  const words = "The ranks are not final yet: 1 result is still to be ranked.";
  expect(await asked(1, true)).toContain(words);
  expect(await asked(1, false)).not.toContain(words);
  expect(await asked(0, true)).not.toContain("The ranks are not final yet");
});

/** platform/staff-interface/results#Test of one section that nobody named */
test("a score that is another over again is left out, and one of a section is called by its title", async () => {
  const score = (identifier: string, value: number) => ({
    identifier,
    value: { base: { float: value } },
    maximum: 20,
  });
  const outcomes = [
    score("SCORE", 12),
    score("P1", 12),
    score("S1", 5),
    score("S2", 7),
  ];
  const sections = ["Reading", "Listening"].map((title, place) => ({
    identifier: `S${String(place + 1)}`,
    title,
  }));
  const linesOf = (scopes: readonly Scope[]) => {
    answerRequests((path) =>
      path.startsWith("/v1/attempts/")
        ? { ...CORRECTED.attempts[0], ...RESULT, outcomes }
        : path.startsWith("/v1/tests/")
          ? {
              outcomes,
              parts: [{ identifier: "P1", title: "P1", sections }],
            }
          : CLOSED,
    );
    const { host } = showScreen(
      <AttemptResult examination="exm_1" id="att_1" scopes={scopes} />,
    );
    return () =>
      [...host.querySelectorAll("section:last-of-type .provatia-row")].map(
        (row) => row.textContent,
      );
  };
  const reader = ["results:read", "examinations:read"] as const;
  const of = (value: number) => WORDS.scoreOf(String(value), "20");

  await expect
    .poll(linesOf([...reader, "content:read"]))
    .toEqual([
      `${WORDS.total}${of(12)}`,
      `Reading${of(5)}`,
      `Listening${of(7)}`,
    ]);
  // Whoever may not read the test sees each as the result has it.
  await expect
    .poll(linesOf(reader))
    .toEqual([
      `${WORDS.total}${of(12)}`,
      `P1${of(12)}`,
      `S1${of(5)}`,
      `S2${of(7)}`,
    ]);
});

/** platform/staff-interface/results#Points beside a score out of 100 */
test("the points of a test of one section stand once beside a total out of 100", async () => {
  const outcomes = [
    ["SCORE", 74.29, 100],
    ["P1", 26, 35],
    ["S1", 26, 35],
  ].map(([identifier, value, maximum]) => ({
    identifier,
    value: { base: { float: value } },
    maximum,
  }));
  const sections = [{ identifier: "S1", title: "Kimia" }];
  answerRequests((path) =>
    path.startsWith("/v1/attempts/")
      ? { ...CORRECTED.attempts[0], ...RESULT, outcomes }
      : path.startsWith("/v1/tests/")
        ? { outcomes, parts: [{ identifier: "P1", title: "Kimia", sections }] }
        : CLOSED,
  );
  const { host } = showScreen(
    <AttemptResult
      examination="exm_1"
      id="att_1"
      scopes={["results:read", "examinations:read", "content:read"]}
    />,
  );
  await expect
    .poll(() =>
      [...host.querySelectorAll("section:last-of-type .provatia-row")].map(
        (row) => row.textContent,
      ),
    )
    .toEqual([
      `${WORDS.total}${WORDS.scoreOf("74.29", "100")}`,
      `Kimia${WORDS.scoreOf("26", "35")}`,
    ]);
});

/** platform/staff-interface/results#Ability from before a corrected key */
test("an ability that a rescoring left says so, and to who may change it, what to do", async () => {
  const ability = { identifier: "THETA", label: "Ability" };
  const result = {
    outcomes: [{ ...ability, value: { base: { float: 0.4 } } }],
    engine_outcomes: [
      { ...ability, number_type: "float", awaited: false, outdated: true },
    ],
  };
  const { outdated, outdatedRemedy, change } = WORDS.engine;
  for (const mayChange of [false, true]) {
    const host = resultShown(result, [
      "results:read",
      ...(mayChange ? (["results:write"] as const) : []),
    ]);
    await expect.poll(() => host.textContent).toContain(outdated);
    expect(host.textContent.includes(outdatedRemedy(change))).toBe(mayChange);
  }
});

/** platform/staff-interface/results#Scores that rest on one nobody has given */
/** platform/staff-interface/results#Question whose score is awaited */
test("a score nobody gave, one that counts it, and a question not scored yet wait for a score, and one that is none is said to be none", async () => {
  const opened = { opened: true, maximum: 5, duration: 40, version: 1 };
  const shown = (status: string) =>
    resultShown(
      {
        status,
        outcomes: [
          { identifier: "LEVEL", value: { base: null } },
          { identifier: "NILAI_AKHIR", maximum: 100 },
          { identifier: "SKD", maximum: 550 },
        ],
        engine_outcomes: [
          {
            identifier: "SKD",
            label: "Nilai SKD",
            number_type: "float",
            minimum: 0,
            maximum: 550,
            awaited: true,
          },
        ],
        items: [
          { ...opened, key: "RECORDING", number: 1, outcomes: {} },
          question(2, { correct: undefined, outcomes: {} }),
          question(3, {
            correct: true,
            chosen_labels: ["C"],
            outcomes: { SCORE: { base: { float: 5 } } },
          }),
          { ...opened, key: "NOTE", outcomes: {}, maximum: undefined },
        ],
      },
      ["results:read", "examinations:read"],
    );

  const host = shown("awaiting_outcome");

  const othersOf = (of: HTMLElement) =>
    [...of.querySelectorAll("section")].at(-1)?.textContent;
  await expect
    .poll(() => othersOf(host))
    .toBe(
      `${WORDS.otherScores}LEVELNoneNILAI_AKHIRWaits for a scoreNilai SKDWaits for a score`,
    );
  expect(answersSaid(host)).toEqual([
    "Question 1 Waits for a score",
    "Question 2 Waits for a score",
    "Question 3 Answered C, right. 5 of 5",
    "NOTE ",
  ]);
  expect(host.textContent).toContain("1 of 1 right.");
  // A cancelled result waits for nothing.
  const cancelled = shown("cancelled");
  await expect
    .poll(() => othersOf(cancelled))
    .toBe(`${WORDS.otherScores}LEVELNoneNILAI_AKHIRNoneNilai SKDNone`);
  expect(cancelled.textContent).not.toContain(WORDS.engine.heading);
  expect(cancelled.textContent).toContain(WORDS.neverReleased);
  expect(cancelled.textContent).not.toContain(WORDS.candidateReads);
});

/** platform/staff-interface/results#Score of an earlier stage */
test("a result leads to the screen of its candidate to enter a score from elsewhere, and later to change it", async () => {
  const scopes: readonly Scope[] = [
    "results:read",
    "results:write",
    "examinations:read",
  ];
  const needed = {
    identifier: "SKD",
    label: "Nilai SKD",
    number_type: "float",
  };
  const examination = {
    ...CLOSED,
    candidate_needs: { parts: [], scores: [needed] },
  };
  const wayFrom = (host: HTMLElement, name: string) =>
    [...host.querySelectorAll("a")]
      .find((link) => (link.ariaLabel ?? link.textContent) === name)
      ?.getAttribute("href");
  const skd = { identifier: "SKD", maximum: 550 };
  const screen = "/examinations/exm_1/candidates/ent_1";

  const awaiting = resultShown(
    { entry: "ent_1", status: "awaiting_outcome", outcomes: [skd] },
    scopes,
    examination,
  );
  await expect
    .poll(() => wayFrom(awaiting, WORDS.engine.atCandidate))
    .toBe(screen);
  expect(awaiting.textContent).toContain(WORDS.engine.awaited("Nilai SKD"));

  const given = resultShown(
    {
      entry: "ent_1",
      outcomes: [{ ...skd, value: { base: { float: 350 } } }],
    },
    scopes,
    examination,
  );
  await expect
    .poll(() => wayFrom(given, WORDS.engine.changeOf("Nilai SKD")))
    .toBe(screen);
  expect(given.textContent).not.toContain(WORDS.engine.heading);

  // A result that waits for its cohort scores does not show a score that its
  // entry holds.
  const computed = resultShown(
    { entry: "ent_1", status: "awaiting_cohort_scores", outcomes: [skd] },
    scopes,
    examination,
  );
  await expect
    .poll(() => computed.textContent)
    .toContain(`Nilai SKD${WORDS.awaited}`);
  expect(computed.textContent).not.toContain(WORDS.engine.heading);
});

/** platform/staff-interface/results#Result opened while its examination is rescored */
test("the result of an attempt says how far a rescoring is, and shows what it changed once it has ended", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  onTestFinished(() => {
    vi.useRealTimers();
  });
  let isRescored = false;
  const result = { ...CORRECTED.attempts[0], ...RESULT };
  answerRequests((path) =>
    path.startsWith("/v1/attempts/")
      ? isRescored
        ? {
            ...result,
            candidate_outcomes: [
              { identifier: "SCORE", value: { base: { float: 2 } } },
            ],
            rank: { rank: 7, ranked: 9, final: true, to_rank: 0 },
          }
        : {
            ...result,
            status: "awaiting_rescoring",
            candidate_outcomes: [{ identifier: "SCORE" }],
          }
      : {
          ...CLOSED,
          rank: { shown_to_candidates: true },
          rescoring: isRescored
            ? undefined
            : {
                attempts_rescored: 1,
                attempts_remaining: 1,
                attempts_skipped: 0,
              },
        },
  );
  const { host } = showScreen(
    <AttemptResult
      examination="exm_1"
      id="att_1"
      scopes={["results:read", "examinations:read"]}
    />,
  );
  await vi.waitFor(() => {
    expect(host.textContent).toContain(WORDS.rescoringProgress(1, 2, 0));
  });
  const [status, scores] = [
    host.querySelector("p[role=status]"),
    host.querySelector("section"),
  ];
  expect(status?.textContent).toContain(WORDS.untilRescored);
  expect(scores?.textContent).toContain(`${WORDS.total}${WORDS.awaited}`);
  expect(host.textContent).toContain(WORDS.statuses.awaiting_rescoring);
  expect(status?.compareDocumentPosition(scores ?? host)).toBe(
    Node.DOCUMENT_POSITION_FOLLOWING,
  );

  isRescored = true;
  await vi.advanceTimersByTimeAsync(2000);
  await vi.waitFor(() => {
    expect(host.textContent).toContain(`${WORDS.total}2`);
  });
  expect(host.textContent).toContain(WORDS.scoreOf("7", "9"));
  expect(host.textContent).not.toContain(WORDS.rescoringProgress(1, 2, 0));
});

/** platform/staff-interface/results#Rescoring begun while a result is open */
test("the open result of an attempt gives up its score once a colleague's rescoring has begun, also one that ends between two readings", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  onTestFinished(() => {
    vi.useRealTimers();
  });
  let score: number | undefined = 3;
  let of: object = {};
  answerRequests((path) =>
    path.startsWith("/v1/attempts/")
      ? {
          ...CORRECTED.attempts[0],
          ...RESULT,
          ...(score === undefined ? { status: "awaiting_rescoring" } : {}),
          candidate_outcomes: [
            {
              identifier: "SCORE",
              ...(score === undefined
                ? {}
                : { value: { base: { float: score } } }),
            },
          ],
        }
      : { ...CLOSED, ...of },
  );
  const { host } = showScreen(
    <AttemptResult
      examination="exm_1"
      id="att_1"
      scopes={["results:read", "examinations:read"]}
    />,
  );
  const shows = async (total: string) => {
    await vi.waitFor(() => {
      expect(host.textContent).toContain(`${WORDS.total}${total}`);
    });
  };
  await shows("3");

  score = undefined;
  of = {
    rescoring: {
      attempts_rescored: 0,
      attempts_remaining: 2,
      attempts_skipped: 0,
    },
  };
  await vi.advanceTimersByTimeAsync(15_000);
  await shows(WORDS.awaited);
  expect(host.textContent).toContain(WORDS.rescoringProgress(0, 2, 0));

  const ended = { scores_changed: 1, ranks_changed: 0 };
  score = 2;
  of = { last_rescoring: { ...ended, ended_at: "2027-02-03T10:00:00Z" } };
  await vi.advanceTimersByTimeAsync(2000);
  await shows("2");

  score = 1;
  of = { last_rescoring: { ...ended, ended_at: "2027-02-03T11:00:00Z" } };
  await vi.advanceTimersByTimeAsync(15_000);
  await shows("1");
});

/**
 * platform/rescoring#End the assessment platform has not read
 * platform/staff-interface/results#Results that kept a score
 */
test("the results are read again once a rescoring has ended for the assessment platform too, say what it changed, and no more", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  onTestFinished(() => {
    vi.useRealTimers();
  });
  let rescoring: object | undefined = {
    attempts_rescored: 1,
    attempts_remaining: 1,
    attempts_skipped: 0,
  };
  const asked = answerRequests((path) =>
    path.endsWith("/results")
      ? { data: [CORRECTED] }
      : path.endsWith("/release")
        ? { ...RELEASED, not_rescored: rescoring === undefined ? 1 : 0 }
        : {
            ...CLOSED,
            rescoring,
            ...(rescoring === undefined
              ? { last_rescoring: { scores_changed: 531, ranks_changed: 0 } }
              : {}),
          },
  );
  const counted = () =>
    asked().filter((path) => path.endsWith("/release")).length;
  const { host } = showScreen(
    <ExaminationResults id="exm_1" scopes={["results:read"]} />,
  );
  await vi.waitFor(() => {
    expect(host.textContent).toContain(WORDS.rescoringProgress(1, 2, 0));
  });
  rescoring = {
    attempts_rescored: 0,
    attempts_remaining: 0,
    attempts_skipped: 0,
  };
  await vi.advanceTimersByTimeAsync(2000);
  await vi.waitFor(() => {
    expect(host.textContent).toContain(WORDS.isRescored);
  });
  expect(counted()).toBe(1);

  rescoring = undefined;
  await vi.advanceTimersByTimeAsync(2000);

  await vi.waitFor(() => {
    expect(host.textContent).toContain(WORDS.notRescoredCount(1));
  });
  const said = host.querySelector("[role=status]");
  expect(said?.textContent).toBe("Last rescoring: 531 scores changed");
  expect(said?.querySelector("a")?.getAttribute("href")).toBe(
    "/examinations/exm_1/results/rescoring/changes",
  );
  await vi.advanceTimersByTimeAsync(60_000);
  expect(counted()).toBe(2);
});

/** platform/staff-interface/results#Rescoring of an examination with cohort scores */
test("the results say that the cohort scores are computed after a rescoring, and then what it changed", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  let computing = true;
  answerRequests((path) =>
    path.endsWith("/results")
      ? { data: [] }
      : path.endsWith("/release")
        ? { ...NO_RESULT, keys_counted: false }
        : {
            ...CLOSED,
            cohort_scoring: { computing },
            ...(computing
              ? {}
              : { last_rescoring: { scores_changed: 812, ranks_changed: 0 } }),
          },
  );
  const { host } = showScreen(
    <ExaminationResults id="exm_1" scopes={["results:read"]} />,
  );
  const said = () => host.querySelector("[role=status]")?.textContent;
  await vi.waitFor(() => {
    expect(said()).toBe(WORDS.computingCohortScores);
  });
  await vi.advanceTimersByTimeAsync(2000);
  expect(said()).toBe(WORDS.computingCohortScores);

  computing = false;
  await expect
    .poll(async () => {
      await vi.advanceTimersByTimeAsync(2000);
      return said();
    })
    .toBe("Last rescoring: 812 scores changed");
});

/** platform/staff-interface/results#Results opened as the examination closes */
test("the results say that the answers are being counted, beside what the last rescoring changed, and then show the questions to check", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  let counting = true;
  const asked = answerRequests((path) =>
    path.endsWith("/results")
      ? { data: [] }
      : path.endsWith("/release")
        ? {
            ...NO_RESULT,
            results: 40,
            keys_to_check: counting
              ? []
              : [
                  {
                    number: 2,
                    opened: 40,
                    right: 2,
                    key_doubted: true,
                    corrected: false,
                  },
                ],
            keys_unchecked: [],
            keys_counted: !counting,
            wrong_options_lead: false,
          }
        : {
            ...CLOSED,
            counting_right_answers: counting,
            last_rescoring: { scores_changed: 32, ranks_changed: 0 },
          },
  );
  const { host } = showScreen(
    <ExaminationResults id="exm_1" scopes={["results:read"]} />,
  );
  const said = () => host.querySelector("[role=status]")?.textContent;
  const changed = "Last rescoring: 32 scores changed";
  await vi.waitFor(() => {
    expect(said()).toBe(`${changed}${WORDS.keysToCheck.counting}`);
  });
  await vi.advanceTimersByTimeAsync(4000);
  // The count of a release names every entry, so it is read once more alone.
  const counted = () =>
    asked().filter((path) => path.endsWith("/release")).length;
  expect(counted()).toBe(1);

  counting = false;
  await expect
    .poll(async () => {
      await vi.advanceTimersByTimeAsync(2000);
      return host.textContent;
    })
    .toContain(WORDS.keysToCheck.share("5%"));
  expect(said()).toBe(changed);
  expect(counted()).toBe(2);
});

/**
 * platform/staff-interface/results#Standardised score computed again by hand
 * platform/staff-interface/results#Standardised score beyond the maximum
 * platform/staff-interface/results#Standardised score of an earlier scale
 * platform/staff-interface/results#Standardised score that is due
 * platform/staff-interface/results#Standardised score while that of another candidate is due
 * platform/staff-interface/results#Standardised score of a reinstated candidate
 */
test("a standardised score says how it was computed from the candidate's own, or that its scale is an earlier one", async () => {
  const float = (value: number) => ({ base: { float: value } });
  const scale = {
    computed_at: "2027-01-11T02:00:00Z",
    compared: [
      {
        target: "STD",
        candidates: 59,
        source_mean: 6.389830508474576,
        source_standard_deviation: 2.603888546864661,
      },
    ],
  };
  /**
   * What the result, of which `stated` is said besides, says beside the score
   * `held`, none while it is due, in an examination of which a score `isDue`.
   */
  const besides = async (
    raw: number,
    held: number | undefined,
    stated: object = {},
    isDue = false,
  ) => {
    const score = {
      identifier: "STD",
      label: "Skor baku",
      maximum: 800,
      ...(held === undefined ? {} : { value: float(held) }),
    };
    answerRequests((path) =>
      path.startsWith("/v1/attempts/")
        ? {
            ...CORRECTED.attempts[0],
            ...RESULT,
            candidate_outcomes: [score],
            outcomes: [{ identifier: "RAW", value: float(raw) }, score],
            ...stated,
          }
        : {
            ...CLOSED,
            cohort_scores: [
              {
                method: "standardised",
                source: "RAW",
                target: "STD",
                mean: 500,
                standard_deviation: 100,
              },
            ],
            candidates_read: "nothing",
            cohort_scoring: {
              computing: isDue,
              scales: [scale],
            },
          },
    );
    const { host } = showScreen(
      <AttemptResult
        examination="exm_1"
        id="att_1"
        scopes={["results:read", "examinations:read"]}
      />,
    );
    // Its name while the examination is not read says what candidates read.
    const headings = () =>
      [...host.querySelectorAll("h2")].map((heading) => heading.textContent);
    await expect.poll(headings).toContain(WORDS.scores);
    return host.querySelector(".provatia-row-note > p")?.textContent;
  };
  const over =
    "Over 59 candidates, RAW has the mean 6.3898305085 and the standard deviation 2.6038885469.";
  const computed = `Computed as 500 + 100 × (1 − 6.3898305085) ÷ 2.6038885469. ${over}`;
  expect(await besides(1, 293.01)).toBe(computed);
  expect(await besides(15, 800)).toBe(
    `Computed as 500 + 100 × (15 − 6.3898305085) ÷ 2.6038885469. ${over} ${WORDS.cohort.beyond("800")}`,
  );
  const event = (type: string, day: number) => ({
    type,
    actor: "stf_1",
    occurred_at: `2027-01-${String(day)}T02:00:00Z`,
    reason: "Wrong person",
  });
  const named = { identifier: "RAW", label: "Points", value: float(1) };
  expect(await besides(1, 293.01, { outcomes: [named] })).toBe(
    computed.replace("RAW", "Points"),
  );
  const withdrawals = [event("entry.withdrawn", 10)];
  const withdrawn = { withdrawn: true, withdrawals };
  expect(await besides(1, 288.4, withdrawn)).toBe(WORDS.cohort.ofEarlierScale);
  withdrawals.push(event("entry.reinstated", 12));
  const reinstated = { withdrawn: false, withdrawals };
  expect(await besides(1, 293.01, reinstated)).toBe(computed);
  // Read before a computation whose scale is read after it.
  expect(await besides(1, 288.4)).toBeUndefined();

  const due = { status: "awaiting_cohort_scores" };
  expect(await besides(2, undefined, due)).toBeUndefined();
  expect(await besides(1, undefined, due, true)).toBeUndefined();
  expect(await besides(1, 293.01, {}, true)).toBe(computed);
});

/** platform/staff-interface/results#Results of two examinations to be ranked together */
test("the download says that standardised scores compare within one examination, where it holds one", async () => {
  const more = async (method: "standardised" | "irt_2pl") => {
    answerRequests((path) =>
      path.endsWith("/results")
        ? { data: [] }
        : path.endsWith("/release")
          ? { ...RELEASED, released: 0, results: 0 }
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

  const said = EXAMINATIONS.examinations.standardisedCompare;
  expect(await more("standardised")).toContain(said);
  expect(await more("irt_2pl")).not.toContain(said);
});

/** The name of the saved results of the examination `title`, at any moment. */
function resultsFile(title: string): string {
  return expect.stringMatching(
    new RegExp(String.raw`^results ${title} \d{4}-\d\d-\d\d \d\d\.\d\d\.xlsx$`),
  ) as string;
}

/** platform/staff-interface/examinations#Results of two subjects */
test("the results of each examination are saved under its title", async () => {
  const saved = savedFiles();
  const subjects = ["Mathematics XI, mid-term", "Physics XI, mid-term"];
  for (const [index, title] of subjects.entries()) {
    answerRequests((path) =>
      path.includes("/results/export")
        ? new Response("reference,name\n0041,Ani\n")
        : path.endsWith("/results/answers")
          ? new Response("reference,name\n")
          : path.endsWith("/results")
            ? { data: [CORRECTED] }
            : path.endsWith("/release")
              ? RELEASED
              : { ...CLOSED, title },
    );
    const { host } = showScreen(
      <ExaminationResults
        id={`exm_${String(index)}`}
        scopes={["results:read"]}
      />,
    );
    (await shownButton(host, ENGLISH.more)).click();
    (await shownButton(host, WORDS.export)).click();
    await expect.poll(() => saved).toHaveLength(index + 1);
  }
  expect(saved.map(({ name }) => name)).toEqual(
    subjects.map((title) => resultsFile(title)),
  );
});

test("a download holds those without an attempt, and heads the scores by what the test says", async () => {
  const saved = savedFiles();
  const test = {
    outcomes: [
      { identifier: "SCORE", cardinality: "single", base_type: "float" },
      { identifier: "P1", cardinality: "single", base_type: "float" },
      { identifier: "S1", cardinality: "single", base_type: "float" },
      { identifier: "S2", cardinality: "single", base_type: "float" },
    ],
    parts: [
      {
        identifier: "P1",
        title: "Reading, Writing",
        sections: [
          { identifier: "S1", title: "Reading" },
          { identifier: "S2", title: "Writing" },
        ],
      },
    ],
  };
  const asked = answerRequests((path) =>
    path.includes("/results/export")
      ? new Response("reference,status,SCORE,P1,S1,S2\n0041,absent,,,,\n")
      : path.endsWith("/results/answers")
        ? new Response("reference,name\n")
        : path.endsWith("/results")
          ? { data: [CORRECTED] }
          : path.endsWith("/release")
            ? RELEASED
            : path.startsWith("/v1/tests/")
              ? test
              : {
                  ...CLOSED,
                  test: "tst_1",
                  test_version: 3,
                  scored_test_version: 4,
                },
  );
  const scopes = ["results:read", "examinations:read", "content:read"] as const;
  const { host } = showScreen(
    <ExaminationResults id="exm_1" scopes={scopes} />,
  );
  await expect.poll(asked).toContain("/v1/tests/tst_1?version=4");
  (await shownButton(host, ENGLISH.more)).click();
  (await shownButton(host, WORDS.export)).click();
  await expect.poll(() => saved).toHaveLength(1);

  expect(asked()).toContain(
    "/v1/examinations/exm_1/results/export?labels=true&without_attempt=true",
  );
  expect(await cellsOf(saved[0])).toEqual([
    [
      "Number",
      WORDS.exportHeadings.status,
      "Total",
      "Reading",
      "Writing",
      expect.stringMatching(/^As of /),
    ],
    ["0041", "Absent"],
  ]);
});

/** platform/staff-interface/results#More answers than a workbook takes */
test("a workbook that takes no more answers says so, and the answers are saved as a table of their own", async () => {
  const saved = savedFiles();
  // A longer file than Chromium has a string for, of one row told of as many.
  const table = new Blob(["reference,name\n"]);
  Object.defineProperty(table, "size", { value: 536_870_889 });
  const answered = new Response();
  Object.defineProperty(answered, "blob", {
    value: () => Promise.resolve(table),
  });
  answerRequests((path) =>
    path.includes("/results/export")
      ? new Response("reference,name\n0041,Ani\n")
      : path.endsWith("/results/answers")
        ? answered
        : path.endsWith("/results")
          ? { data: [CORRECTED] }
          : path.endsWith("/release")
            ? RELEASED
            : CLOSED,
  );
  const { host } = showScreen(
    <ExaminationResults id="exm_1" scopes={["results:read"]} />,
  );
  (await shownButton(host, ENGLISH.more)).click();
  (await shownButton(host, WORDS.export)).click();
  await expect.poll(() => host.textContent).toContain(WORDS.withoutAnswers);
  const names = () => saved.map(({ name }) => name);
  await expect.poll(names).toEqual([resultsFile(CLOSED.title)]);
  (await shownButton(host, WORDS.downloadAnswers)).click();

  await expect
    .poll(names)
    .toEqual([resultsFile(CLOSED.title), `Answers ${CLOSED.title}.csv`]);
});

/** platform/staff-interface/results#Answers that cannot be given */
test("the results are saved without the answers where these are refused, and the page says so", async () => {
  const saved = savedFiles();
  answerRequests((path) =>
    path.includes("/results/export")
      ? new Response("reference,name\n0041,Ani\n")
      : path.endsWith("/results/answers")
        ? new Response(null, { status: 500 })
        : path.endsWith("/results")
          ? { data: [CORRECTED] }
          : path.endsWith("/release")
            ? RELEASED
            : CLOSED,
  );
  const { host } = showScreen(
    <ExaminationResults id="exm_1" scopes={["results:read"]} />,
  );
  (await shownButton(host, ENGLISH.more)).click();
  (await shownButton(host, WORDS.export)).click();

  await expect.poll(() => host.textContent).toContain(WORDS.withoutAnswers);
  await expect
    .poll(() => saved.map(({ name }) => name))
    .toEqual([resultsFile(CLOSED.title)]);
  expect(host.querySelector('[role="alert"]')).toBeNull();
});

/** platform/staff-interface/results#Reports of one room */
test("the score reports of the room chosen are saved as one file, named after the examination and the room", async () => {
  const words = EXAMINATIONS_IN_INDONESIAN.results;
  const asked: unknown[] = [];
  let examination: object = {
    ...CLOSED,
    score_reports: true,
    rooms: [roomWith("Lab 1", 20), roomWith("Lab 2", 20)],
  };
  answerRequests((path, body) => {
    if (path.endsWith("/results/reports")) {
      asked.push(JSON.parse(body ?? ""));
      return {};
    }
    return path.endsWith("/results")
      ? { data: [CORRECTED] }
      : path.endsWith("/release")
        ? RELEASED
        : examination;
  });
  const saved = savedFiles();
  const more = async () => {
    const { host } = showScreen(
      <LocaleContext value={{ language: "id", strings: INDONESIAN }}>
        <ExaminationResults id="exm_1" scopes={["results:read"]} />
      </LocaleContext>,
    );
    (await shownButton(host, INDONESIAN.more)).click();
    await expect.poll(() => host.textContent).toContain(words.export);
    return host;
  };

  const host = await more();
  await page.getByLabelText(words.reportsOf).selectOptions("Lab 2");
  (await shownButton(host, words.downloadReports)).click();

  await expect
    .poll(() => saved.map(({ name }) => name))
    .toEqual([`laporan skor ${CLOSED.title} Lab 2.pdf`]);
  expect(asked).toEqual([
    { language: "id", time_zone: localTimeZone(), room: "Lab 2" },
  ]);
  expect(host.textContent).toContain(words.reportsPurpose);

  examination = { ...CLOSED, score_reports: false };
  expect((await more()).textContent).not.toContain(words.downloadReports);
});
