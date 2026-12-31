/** Withdrawing the candidate of a result after the close, and the way back. */
import type { ResultOfOneAttempt, Scope } from "@provatia/platform-client";
import { expect, test } from "vitest";

import { ENGLISH as EXAMINATIONS } from "../../../../../src/locales/examinations/english.ts";
import { AttemptResult } from "../../../../../src/screens/examinations/results/attempt-result.tsx";
import { ExaminationResults } from "../../../../../src/screens/examinations/results/examination-results.tsx";
import { WithdrawalScreen } from "../../../../../src/screens/examinations/results/withdrawal.tsx";
import { shownMoment } from "../../../../../src/time/shown.ts";
import { NO_RESULT } from "../../../../release-counts.ts";
import {
  answerRequests,
  buttonOf,
  press,
  showScreen,
  typeAtOnce,
} from "../../../../support.tsx";

const { withdrawals: WORDS, results: RESULT_WORDS } = EXAMINATIONS;

/** The scopes of the role "Results". */
const RESULTS: readonly Scope[] = [
  "examinations:read",
  "marks:read",
  "results:read",
  "results:release",
];

/** A released result. */
const RESULT: ResultOfOneAttempt = {
  attempt: "att_1",
  examination: "exm_1",
  examination_title: "Tryout SKD 3",
  test_title: "SKD",
  test_version: 1,
  entry: "ent_1",
  name: "Budi Santoso",
  reference: "2027-0042",
  attempts: [{ attempt: "att_1", number: 1, ranked: false }],
  completed_at: "2027-02-01T09:00:00Z",
  released_at: "2027-02-03T08:00:00Z",
  withdrawn: false,
  withdrawals: [],
  status: "final",
  cancellable: false,
  candidate_outcomes: [],
  outcomes: [],
  sections_cut_short: [],
  engine_outcomes: [],
  revisions: [],
  items: [],
};

/** Where the result leads to its withdrawal, or to the way back. */
const LEADS = 'a[href="/examinations/exm_1/results/att_1/withdrawal"]';

/**
 * platform/staff-interface/results#Scores of a withdrawn candidate
 * platform/staff-interface/results#Result of a candidate who was moved
 */
test("the result of a withdrawn candidate says what their code tells them, and not that they read the scores", async () => {
  const total = { identifier: "SCORE", value: { base: { float: 13 } } };
  const sectionsOf = async (members: Partial<ResultOfOneAttempt>) => {
    answerRequests((path) =>
      path.startsWith("/v1/attempts/")
        ? {
            ...RESULT,
            candidate_outcomes: [{ ...total, maximum: 13 }],
            outcomes: [total],
            ...members,
          }
        : { id: "exm_1", candidates_read: "score" },
    );
    const { host } = showScreen(
      <AttemptResult examination="exm_1" id="att_1" scopes={RESULTS} />,
    );
    await expect.poll(() => host.textContent).toContain("13 of 13");
    return [...host.querySelectorAll("section")]
      .slice(0, 2)
      .map((section) => section.textContent);
  };
  const { candidateReads, readsMove, readsWithdrawal } = RESULT_WORDS;
  const { scores, total: name } = RESULT_WORDS;

  expect((await sectionsOf({}))[0]).toBe(`${candidateReads}${name}13 of 13`);
  const unread = `${scores}${name}13 of 13`;
  const withdrawal = {
    type: "entry.withdrawn",
    actor: "stf_tuti",
    occurred_at: "2027-02-10T04:12:00Z",
    reason: "Someone else sat for them",
  };
  expect(
    await sectionsOf({ withdrawn: true, withdrawals: [withdrawal] }),
  ).toEqual([`${candidateReads}${readsWithdrawal}`, unread]);
  // A move is no withdrawal that a request asked for.
  expect(await sectionsOf({ withdrawn: true })).toEqual([
    `${candidateReads}${readsMove}`,
    unread,
  ]);
});

/** platform/staff-interface/results#Result withdrawn and given back */
test("the candidate of a released result is withdrawn with a reason, which the result then says, and reinstated with another", async () => {
  let result = RESULT;
  const sent: unknown[] = [];
  answerRequests((path, body) => {
    const made = /\/entries\/ent_1\/(withdrawal|reinstatement)$/.exec(path);
    if (made === null) {
      return path.startsWith("/v1/attempts/")
        ? result
        : path === "/v1/examinations/exm_1"
          ? { id: "exm_1", title: "Tryout SKD 3", state: "closed" }
          : { data: [] };
    }
    const { reason } = JSON.parse(body ?? "") as { readonly reason: string };
    sent.push([made[1], reason]);
    const withdrawn = made[1] === "withdrawal";
    result = {
      ...result,
      withdrawn,
      withdrawals: [
        ...result.withdrawals,
        {
          type: withdrawn ? "entry.withdrawn" : "entry.reinstated",
          actor: "stf_tuti",
          occurred_at: `2027-02-1${withdrawn ? "0" : "4"}T04:12:00Z`,
          reason,
        },
      ],
    };
    return { id: "ent_1", state: withdrawn ? "withdrawn" : "completed" };
  });
  const read = async (link: string) => {
    const { host } = showScreen(
      <AttemptResult examination="exm_1" id="att_1" scopes={RESULTS} />,
    );
    await expect.poll(() => host.querySelector(LEADS)?.textContent).toBe(link);
    return host;
  };
  const send = async (
    words: typeof WORDS.withdrawal | typeof WORDS.reinstatement,
    reason: string,
  ) => {
    const { host } = showScreen(
      <WithdrawalScreen examination="exm_1" attempt="att_1" />,
    );
    await expect.poll(() => host.querySelector("textarea")).not.toBeNull();
    for (const follows of [...words.follows, WORDS.reasonDescription]) {
      expect(host.textContent).toContain(follows);
    }
    const field = host.querySelector("textarea");
    if (field !== null) {
      typeAtOnce(field, reason);
    }
    const made = sent.length;
    press(buttonOf(host, words.heading("Budi Santoso")));
    await expect.poll(() => sent.length).toBe(made + 1);
  };
  const since = WORDS.since(shownMoment("2027-02-10T04:12:00Z", "en"));
  const recording = "Another person in the recording of 09:14";
  const refuted = "Identity confirmed on 14 May";

  const before = await read(WORDS.withdrawal.heading("Budi Santoso"));
  expect(before.textContent).not.toContain(since);
  await send(WORDS.withdrawal, recording);
  const withdrawn = await read(WORDS.reinstatement.heading("Budi Santoso"));
  const said = withdrawn.querySelector(".provatia-notice")?.textContent;
  expect(said).toContain(since);
  expect(said).toContain(recording);
  await send(WORDS.reinstatement, refuted);
  const after = await read(WORDS.withdrawal.heading("Budi Santoso"));

  expect(sent).toEqual([
    ["withdrawal", recording],
    ["reinstatement", refuted],
  ]);
  expect(after.querySelector(".provatia-notice")).toBeNull();
  const history = [...after.querySelectorAll(".staff-written")];
  expect(history.map(({ textContent }) => textContent)).toEqual([
    refuted,
    recording,
  ]);
});

/** An open examination's candidate is withdrawn among its candidates. */
test("a result of an open examination, of a moved entry, or read by who releases none leads to no withdrawal", async () => {
  const shown = async (
    scopes: readonly Scope[],
    state: string,
    result: ResultOfOneAttempt,
  ) => {
    const asked = answerRequests((path) =>
      path.startsWith("/v1/attempts/")
        ? result
        : path === "/v1/examinations/exm_1"
          ? { id: "exm_1", title: "Tryout SKD 3", state }
          : { data: [] },
    );
    const { host } = showScreen(
      <AttemptResult examination="exm_1" id="att_1" scopes={scopes} />,
    );
    await expect.poll(() => host.textContent).toContain(result.name);
    if (scopes.includes("results:release")) {
      await expect.poll(asked).toContain("/v1/examinations/exm_1");
    }
    return host;
  };
  const moved = { ...RESULT, withdrawn: true };

  const open = await shown(RESULTS, "published", RESULT);
  const elsewhere = await shown(RESULTS, "closed", moved);
  const reader = await shown(["results:read"], "closed", RESULT);

  await expect.poll(() => elsewhere.textContent).toContain(WORDS.byMove);
  for (const host of [open, elsewhere, reader]) {
    expect(host.querySelector(LEADS)).toBeNull();
  }
});

/** platform/staff-interface/results#Withdrawn candidate in the list of results */
test("the row of a withdrawn candidate says so, and gives them no rank", async () => {
  const entry = {
    entry: "ent_1",
    name: "Budi Santoso",
    reference: "2027-0042",
    released_at: "2027-02-03T08:00:00Z",
    withdrawn: true,
    attempts: [
      {
        attempt: "att_1",
        number: 1,
        status: "final",
        outcomes: [],
        sections_cut_short: [],
        terminated: false,
        not_rescored: false,
      },
    ],
    reports: [],
  };
  answerRequests((path) =>
    path.endsWith("/results")
      ? { data: [entry] }
      : path.endsWith("/release")
        ? NO_RESULT
        : {
            id: "exm_1",
            title: "Tryout SKD 3",
            state: "closed",
            replacements: [],
          },
  );
  const { host } = showScreen(
    <ExaminationResults id="exm_1" scopes={["results:read"]} />,
  );
  await expect
    .poll(() => host.querySelector(".provatia-row-note > p")?.textContent)
    .toBe(
      [
        "2027-0042",
        EXAMINATIONS.examinations.entryStates.withdrawn,
        EXAMINATIONS.results.isReleased,
      ].join(", "),
    );
});
