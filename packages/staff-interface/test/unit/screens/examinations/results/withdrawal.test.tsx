/** Withdrawing the candidate of a result, and taking either verdict back. */
import type { ResultOfOneAttempt, Scope } from "@provatia/platform-client";
import { expect, test } from "vitest";

import { ENGLISH } from "../../../../../src/locales/english.ts";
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
  refused,
  settle,
  shownButton,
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

const UNRELEASED: ResultOfOneAttempt = {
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
  terminated: false,
  withdrawn: false,
  withdrawals: [],
  terminations: [],
  status: "final",
  cancellable: false,
  candidate_outcomes: [],
  outcomes: [],
  sections_cut_short: [],
  engine_outcomes: [],
  revisions: [],
  items: [],
};

/** A released result. */
const RESULT: ResultOfOneAttempt = {
  ...UNRELEASED,
  released_at: "2027-02-03T08:00:00Z",
};

/** Its examination, closed, with ranks, score reports, and cohort scores. */
const EXAMINATION = {
  id: "exm_1",
  title: "Tryout SKD 3",
  state: "closed",
  candidates_read: "score",
  score_reports: true,
  rank: { outcomes: ["SCORE"], shown_to_candidates: true },
  cohort_scores: [],
};

/** The verdicts that the screen gives and takes back. */
type Verdict = "hold" | "reinstatement" | "termination-lifting" | "withdrawal";

/** What the screen of `verdict` says follows, but where one of `left` is so. */
const followsOf = (verdict: Verdict, ...left: readonly string[]) =>
  WORDS[verdict].follows.flatMap((follows) =>
    typeof follows === "string"
      ? [follows]
      : left.includes(follows.where)
        ? []
        : [follows.says],
  );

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
          ? EXAMINATION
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
  const send = async (verdict: Verdict, reason: string) => {
    const { host } = showScreen(
      <WithdrawalScreen examination="exm_1" attempt="att_1" />,
    );
    await expect.poll(() => host.querySelector("textarea")).not.toBeNull();
    for (const follows of [
      ...followsOf(verdict),
      WORDS.reasonDescriptions.withResult,
    ]) {
      expect(host.textContent).toContain(follows);
    }
    const field = host.querySelector("textarea");
    if (field !== null) {
      typeAtOnce(field, reason);
    }
    const made = sent.length;
    press(buttonOf(host, WORDS[verdict].heading("Budi Santoso")));
    await expect.poll(() => sent.length).toBe(made + 1);
  };
  const since = WORDS.since(shownMoment("2027-02-10T04:12:00Z", "en"));
  const recording = "Another person in the recording of 09:14";
  const refuted = "Identity confirmed on 14 May";

  const before = await read(WORDS.withdrawal.heading("Budi Santoso"));
  expect(before.textContent).not.toContain(since);
  await send("withdrawal", recording);
  const withdrawn = await read(WORDS.reinstatement.heading("Budi Santoso"));
  const said = withdrawn.querySelector(".provatia-notice")?.textContent;
  expect(said).toContain(since);
  expect(said).toContain(recording);
  await send("reinstatement", refuted);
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

/** platform/staff-interface/actions#Candidate withdrawn for another cause meanwhile */
test("a candidate withdrawn again for another cause is taken back only once that is shown", async () => {
  const withdrawnFor = (reason: string, hour: string) =>
    ({
      type: "entry.withdrawn",
      actor: "stf_tuti",
      occurred_at: `2027-02-10T${hour}:00:00Z`,
      reason,
    }) as const;
  const withdrawals = [withdrawnFor("Registered twice", "04")];
  const held = { ...EXAMINATION, candidates_read: "nothing" };
  let sent = 0;
  answerRequests((path, body) => {
    sent += body === undefined ? 0 : 1;
    return body !== undefined
      ? refused(503, "temporarily_unavailable")
      : path === "/v1/examinations/exm_1"
        ? held
        : { ...RESULT, withdrawn: true, withdrawals };
  });
  const { host } = showScreen(
    <WithdrawalScreen examination="exm_1" attempt="att_1" />,
  );
  const heading = WORDS.reinstatement.heading("Budi Santoso");
  const button = await shownButton(host, heading);
  typeAtOnce(
    host.querySelector("textarea") ?? new HTMLTextAreaElement(),
    "Registered once",
  );
  const follows = () =>
    [...host.querySelectorAll(".staff-notes li")].map(
      ({ textContent }) => textContent,
    );
  expect(follows()).toEqual(followsOf("reinstatement", "reading"));
  withdrawals.push(withdrawnFor("Another person sat it", "05"));
  held.candidates_read = "score";

  press(button);

  await expect.poll(() => host.textContent).toContain("Another person sat it");
  await expect.poll(follows).toEqual(followsOf("reinstatement"));
  await expect
    .poll(() => host.querySelector("[role=alert]")?.textContent)
    .toBe(ENGLISH.changedSince);
  expect(sent).toBe(0);
  settle();
  press(await shownButton(host, heading));
  await expect.poll(() => sent).toBe(1);

  // Its answer is lost: sent again, it finds its own work and no one else's.
  withdrawals.push(withdrawnFor("A third cause", "06"));
  settle();
  press(await shownButton(host, heading));
  await expect.poll(() => sent).toBe(2);
});

/** platform/staff-interface/results#Withdrawn by a colleague meanwhile */
test("a candidate whom a colleague has withdrawn is not withdrawn again, and the first reason is shown", async () => {
  const sent: string[] = [];
  answerRequests((path, body) => {
    if (body !== undefined) {
      sent.push(path);
      return refused(409, "entry_withdrawn");
    }
    return {
      ...RESULT,
      ...(sent.length === 0
        ? {}
        : {
            withdrawn: true,
            withdrawals: [
              {
                type: "entry.withdrawn",
                actor: "stf_tuti",
                occurred_at: "2027-02-10T04:12:00Z",
                reason: "Telephone found",
              },
            ],
          }),
    };
  });
  const { host } = showScreen(
    <WithdrawalScreen examination="exm_1" attempt="att_1" />,
  );
  const heading = WORDS.withdrawal.heading("Budi Santoso");
  const button = await shownButton(host, heading);
  typeAtOnce(
    host.querySelector("textarea") ?? new HTMLTextAreaElement(),
    "Another person sat it",
  );

  press(button);
  await expect.poll(() => host.textContent).toContain("Telephone found");
  expect(host.querySelector("[role=alert]")?.textContent).toContain(
    ENGLISH.problems.entry_withdrawn,
  );
  settle();
  press(await shownButton(host, heading));

  await expect.poll(() => sent).toHaveLength(2);
  expect(sent.every((path) => path.endsWith("/withdrawal"))).toBe(true);
});

/**
 * platform/staff-interface/results#Candidate cleared of misconduct
 * platform/staff-interface/results#Result read by who releases none
 */
test("the candidate of a terminated attempt is cleared with a reason by who releases results alone", async () => {
  let result: ResultOfOneAttempt = { ...RESULT, terminated: true };
  const sent: unknown[] = [];
  answerRequests((path, body) => {
    if (path.endsWith("/entries/ent_1/termination-lifting")) {
      sent.push(JSON.parse(body ?? ""));
      result = RESULT;
      return { id: "ent_1", state: "completed" };
    }
    return path.startsWith("/v1/attempts/") ? result : EXAMINATION;
  });
  const words = WORDS["termination-lifting"];
  const offered = async (scopes: readonly Scope[]) => {
    const { host } = showScreen(
      <AttemptResult examination="exm_1" id="att_1" scopes={scopes} />,
    );
    await expect.poll(() => host.textContent).toContain("Budi Santoso");
    const isSaid = host.textContent.includes(RESULT_WORDS.wasTerminated);
    const links = host.querySelectorAll(".staff-actions a");
    return [isSaid, ...[...links].map(({ textContent }) => textContent)];
  };
  const withdraw = WORDS.withdrawal.heading("Budi Santoso");
  const clear = words.heading("Budi Santoso");
  const reads = RESULTS.filter((scope) => scope !== "results:release");

  expect(await offered(reads)).toEqual([true]);
  expect(await offered(RESULTS)).toEqual([true, clear, withdraw]);
  const { host } = showScreen(
    <WithdrawalScreen
      examination="exm_1"
      attempt="att_1"
      verdict="termination-lifting"
    />,
  );
  await expect.poll(() => host.querySelector("textarea")).not.toBeNull();
  for (const said of [
    ...followsOf("termination-lifting"),
    WORDS.reasonDescriptions.withResult,
  ]) {
    expect(host.textContent).toContain(said);
  }
  const field = host.querySelector("textarea");
  if (field !== null) {
    typeAtOnce(field, "The telephone was the invigilator's own");
  }
  press(buttonOf(host, clear));
  await expect.poll(() => sent.length).toBe(1);

  expect(sent).toEqual([{ reason: "The telephone was the invigilator's own" }]);
  expect(await offered(RESULTS)).toEqual([false, withdraw]);
});

/** platform/staff-interface/results#Result held back before its mark */
test("a result that is not released is held back with a reason before its mark and the close, and then says so", async () => {
  let result: ResultOfOneAttempt = {
    ...UNRELEASED,
    status: "awaiting_marking",
  };
  const sent: unknown[] = [];
  answerRequests((path, body) => {
    if (body !== undefined) {
      sent.push([path, JSON.parse(body)]);
      result = {
        ...result,
        hold: {
          held_at: "2027-02-02T04:12:00Z",
          held_by: "stf_tuti",
          reason: "Being looked into",
        },
      };
      return { entries: ["ent_1"] };
    }
    return path.startsWith("/v1/attempts/")
      ? result
      : { ...EXAMINATION, state: "published" };
  });
  const shown = async (scopes: readonly Scope[]) => {
    const { host } = showScreen(
      <AttemptResult examination="exm_1" id="att_1" scopes={scopes} />,
    );
    await expect.poll(() => host.textContent).toContain("Budi Santoso");
    return host;
  };
  const leadsOf = (host: HTMLElement) =>
    [...host.querySelectorAll(".staff-actions a")].map((link) =>
      link.getAttribute("href"),
    );
  const at = "/examinations/exm_1/results/att_1/hold";

  expect(leadsOf(await shown(["results:read"]))).toEqual([]);
  expect(leadsOf(await shown(RESULTS))).toEqual([at]);
  const { host } = showScreen(
    <WithdrawalScreen examination="exm_1" attempt="att_1" verdict="hold" />,
  );
  await expect.poll(() => host.querySelector("textarea")).not.toBeNull();
  for (const said of [
    ...followsOf("hold"),
    WORDS.reasonDescriptions.withHeld,
  ]) {
    expect(host.textContent).toContain(said);
  }
  typeAtOnce(
    host.querySelector("textarea") ?? new HTMLTextAreaElement(),
    "Being looked into",
  );
  press(buttonOf(host, WORDS.hold.heading("Budi Santoso")));
  await expect.poll(() => sent).toHaveLength(1);

  expect(sent).toEqual([
    [
      "/v1/examinations/exm_1/hold",
      { entries: ["ent_1"], reason: "Being looked into" },
    ],
  ]);
  const held = await shown(RESULTS);
  await expect.poll(() => held.textContent).toContain("Being looked into");
  expect(held.textContent).toContain(ENGLISH.actors.colleague);
  expect(leadsOf(held)).toEqual([]);
});

/**
 * platform/staff-interface/results#Verdict taken back where nobody is ranked
 * platform/staff-interface/results#Terminated candidate reinstated
 */
test("what follows names a rank, a score report, and cohort scores only where the candidate gets them", async () => {
  const bare = {
    ...EXAMINATION,
    candidates_read: "nothing",
    score_reports: false,
    rank: undefined,
    cohort_scores: undefined,
  };
  const follows = async (
    members: Partial<ResultOfOneAttempt>,
    examination: object,
    verdict?: "hold" | "termination-lifting",
  ) => {
    answerRequests((path) =>
      path.startsWith("/v1/attempts/")
        ? { ...RESULT, ...members }
        : examination,
    );
    const { host } = showScreen(
      <WithdrawalScreen
        examination="exm_1"
        attempt="att_1"
        {...(verdict === undefined ? {} : { verdict })}
      />,
    );
    await expect.poll(() => host.querySelector("textarea")).not.toBeNull();
    const said = host.querySelectorAll(".staff-notes li");
    return [...said].map(({ textContent }) => textContent);
  };
  const inNone = ["reading", "report", "rank", "cohortScores"];
  const underTheOther = ["report", "rank"];
  const both = { terminated: true, withdrawn: true };

  expect(await follows({}, bare)).toEqual(followsOf("withdrawal", ...inNone));
  expect(await follows({ withdrawn: true }, bare)).toEqual(
    followsOf("reinstatement", ...inNone),
  );
  expect(
    await follows({ terminated: true }, bare, "termination-lifting"),
  ).toEqual(followsOf("termination-lifting", ...inNone));
  expect(await follows(both, EXAMINATION)).toEqual(
    followsOf("reinstatement", ...underTheOther),
  );
  expect(await follows(both, EXAMINATION, "termination-lifting")).toEqual(
    followsOf("termination-lifting", ...underTheOther),
  );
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
