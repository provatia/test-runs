import type { CorrectedContent, Scope } from "@provatia/platform-client";
import { expect, onTestFinished, test } from "vitest";
import { page, userEvent } from "vitest/browser";

import { ENGLISH as EXAMINATIONS } from "../../../../../src/locales/examinations/english.ts";
import { INDONESIAN } from "../../../../../src/locales/examinations/indonesian.ts";
import { ENGLISH } from "../../../../../src/locales/english.ts";
import { Rescoring } from "../../../../../src/screens/examinations/results/rescoring.tsx";
import { shownMoment } from "../../../../../src/time/shown.ts";
import {
  answerRequests,
  buttonOf,
  linkTo,
  refused,
  settle,
  showScreen,
} from "../../../../support.tsx";

const WORDS = EXAMINATIONS.results;

const ADMINISTRATOR = ["content:read", "results:write"] as const;

/** The closed examination that is rescored. */
const CLOSED = {
  id: "exm_1",
  title: "Tryout SKD 3",
  test: "tst_1",
  test_version: 1,
  state: "closed",
  replacements: [],
};

const QUESTION: CorrectedContent = {
  id: "itm_1",
  kind: "item",
  title: "Planets",
  version: 3,
  corrected_at: "2027-01-09T07:05:00Z",
  corrected_by: "Rina Halim",
  leaves_engine_score: false,
  differences: [],
};

const TEST: CorrectedContent = {
  id: "tst_1",
  kind: "test",
  title: "TOEFL ITP Level 1",
  version: 2,
  corrected_at: "2027-01-09T07:20:00Z",
  scoring: ["conversion_table", "pass_mark"],
  leaves_engine_score: false,
  differences: [],
};

/**
 * The page of rescoring where `corrected` was corrected, for a staff member
 * whose scopes are `scopes`, and what it asks of the API to change.
 */
async function shown(
  corrected: readonly CorrectedContent[],
  scopes: readonly Scope[] = ADMINISTRATOR,
) {
  const sent: unknown[] = [];
  history.replaceState(null, "", "/examinations/exm_1/results/rescoring");
  onTestFinished(() => history.replaceState(null, "", "/"));
  answerRequests((path, body) => {
    if (body !== undefined) {
      sent.push([path, JSON.parse(body)]);
    }
    return path.endsWith("/corrected-content") ? { data: corrected } : CLOSED;
  });
  const { host } = showScreen(<Rescoring id="exm_1" scopes={scopes} />);
  await expect
    .poll(() => host.querySelector("h2")?.textContent)
    .toBe(WORDS.correctedSince);
  const rows = [...host.querySelectorAll(".provatia-row")];
  return {
    host,
    sent,
    notes: rows.map((row) =>
      [...row.querySelectorAll(".provatia-row-note p")].map(
        ({ textContent }) => textContent,
      ),
    ),
    buttons: rows.map((row) => row.querySelector("button")?.ariaLabel),
  };
}

/** Presses the button of `title` in `host`, enters `reason`, and rescores. */
async function rescoreWith(host: HTMLElement, title: string, reason: string) {
  buttonOf(host, WORDS.rescoreWith(title)).click();
  const dialog = page.getByRole("dialog", { name: WORDS.asking.title(title) });
  await expect.element(dialog).toBeVisible();
  settle();
  await userEvent.fill(
    dialog.getByRole("textbox", { name: WORDS.reason }),
    reason,
  );
  await userEvent.click(dialog.getByRole("button", { name: WORDS.rescore }));
  return dialog;
}

/** platform/staff-interface/results#Corrected question */
test("what was corrected is listed with what it is, when, and by whom, and rescored with by one button, which asks why", async () => {
  const { host, sent, notes, buttons } = await shown([TEST, QUESTION]);
  expect(notes).toEqual([
    [
      `${WORDS.correctedScoring("conversion table and pass mark")} \u00b7 ${shownMoment(TEST.corrected_at, "en")}`,
    ],
    [
      `${WORDS.correctedQuestion} \u00b7 ${shownMoment(QUESTION.corrected_at, "en")} \u00b7 Rina Halim`,
    ],
  ]);
  expect(buttons).toEqual([
    WORDS.rescoreWith(TEST.title),
    WORDS.rescoreWith(QUESTION.title),
  ]);
  await rescoreWith(host, QUESTION.title, "C is right, and not B");
  await expect
    .poll(() => location.pathname)
    .toBe("/examinations/exm_1/results");
  expect(sent).toEqual([
    [
      "/v1/examinations/exm_1/rescoring",
      { item: "itm_1", version: 3, reason: "C is right, and not B" },
    ],
  ]);
});

test("the page says before the press, in either language, that released results change too", async () => {
  const { host } = await shown([QUESTION]);
  expect(host.textContent).toContain(WORDS.rescoreConsequences);
  expect(WORDS.rescoreConsequences).toContain("released results change too");
  expect(INDONESIAN.results.rescoreConsequences).toContain(
    "hasil yang sudah dirilis ikut berubah",
  );
});

test("the scoring of a corrected test is asked for by the version of the test", async () => {
  const { host, sent } = await shown([{ ...TEST, scoring: [] }]);
  expect(host.textContent).toContain(WORDS.rescoredScoring);
  await rescoreWith(host, TEST.title, "The decree says 81");
  await expect
    .poll(() => sent)
    .toEqual([
      [
        "/v1/examinations/exm_1/rescoring",
        { test_version: 2, reason: "The decree says 81" },
      ],
    ]);
});

/** platform/staff-interface/results#Rescoring without a reason */
test("without a reason nothing is rescored, and the dialog says what to enter", async () => {
  answerRequests((path, body) =>
    body !== undefined
      ? refused(422, "invalid_request", ["/reason"])
      : path.endsWith("/corrected-content")
        ? { data: [QUESTION] }
        : CLOSED,
  );
  const { host } = showScreen(<Rescoring id="exm_1" scopes={ADMINISTRATOR} />);
  await expect.poll(() => host.textContent).toContain(QUESTION.title);
  const dialog = await rescoreWith(host, QUESTION.title, "");
  await expect
    .poll(() => dialog.element().textContent)
    .toContain(WORDS.asking.rules["/reason"]);
  expect(document.activeElement).toBe(
    dialog.getByRole("textbox", { name: WORDS.reason }).element(),
  );
});

/** platform/staff-interface/results#Question annulled in session A */
test("a question annulled in another examination names it and why, and leads to its page", async () => {
  const annulled: CorrectedContent = {
    ...QUESTION,
    version: 1,
    annulled_in: {
      examination: "exm_0",
      title: "Session A",
      reason: "B and C are both right",
    },
  };
  const { host, notes, buttons } = await shown([annulled, QUESTION]);
  expect(notes).toEqual([
    [
      `${WORDS.correctedQuestion} \u00b7 ${shownMoment(QUESTION.corrected_at, "en")} \u00b7 Rina Halim`,
      WORDS.annulledIn("Session A", "B and C are both right"),
    ],
    [expect.any(String)],
  ]);
  expect(buttons).toEqual([undefined, WORDS.rescoreWith(QUESTION.title)]);
  const link = host.querySelector(
    `a[aria-label="${WORDS.openQuestionOf(QUESTION.title)}"]`,
  );
  expect(link?.getAttribute("href")).toBe("/item-bank/itm_1");
});

/** platform/staff-interface/results#Two administrators rescore at once */
test("what a colleague has just rescored with is said to be used, and leaves the list", async () => {
  let isUsed = false;
  answerRequests((path, body) => {
    if (body !== undefined) {
      isUsed = true;
      return refused(422, "invalid_request", ["/version"]);
    }
    return path.endsWith("/corrected-content")
      ? { data: isUsed ? [] : [QUESTION] }
      : CLOSED;
  });
  const { host } = showScreen(<Rescoring id="exm_1" scopes={ADMINISTRATOR} />);
  await expect.poll(() => host.textContent).toContain(QUESTION.title);
  const dialog = await rescoreWith(host, QUESTION.title, "C is right");
  await expect.element(dialog).not.toBeInTheDocument();
  await expect.poll(() => host.textContent).toContain(WORDS.noCorrection);
  expect(host.textContent).toContain(WORDS.correctedMeanwhile);
  expect(host.textContent).not.toContain("/version");
});

/** platform/staff-interface/examinations#Rescored while an interview is taken back */
test("a rescoring refused for a released result that lacks a score leads to it by name", async () => {
  answerRequests((path, body) =>
    body !== undefined
      ? refused(409, "source_missing", [], ["att_2"])
      : path === "/v1/attempts/att_2/result"
        ? { name: "Rina Halim" }
        : path.endsWith("/corrected-content")
          ? { data: [QUESTION] }
          : CLOSED,
  );
  const { host } = showScreen(<Rescoring id="exm_1" scopes={ADMINISTRATOR} />);
  await expect.poll(() => host.textContent).toContain(QUESTION.title);
  const dialog = await rescoreWith(host, QUESTION.title, "C is right");
  await expect
    .poll(() => linkTo(dialog.element(), "/examinations/exm_1/results/att_2"))
    .toBe("The result of Rina Halim");
  expect(dialog.element().textContent).toContain(
    ENGLISH.problems.source_missing,
  );
});

/** platform/rescoring#Maximum mistyped */
test("a version that does not allow marks given says how many answers have one", async () => {
  const { notes } = await shown([
    { ...TEST, items: 1, marks_out_of_range: 2 },
    { ...QUESTION, marks_out_of_range: 0 },
  ]);
  expect(notes.map((said) => said.slice(1))).toEqual([
    [WORDS.correctedWithIt(1), WORDS.marksOutOfRange(2)],
    [],
  ]);
});

/** platform/staff-interface/results#Ability from before a corrected key */
test("a question corrected in an adaptive test says beforehand that a score of its engine stays", async () => {
  for (const leaves of [false, true]) {
    const { host } = await shown([
      { ...QUESTION, leaves_engine_score: leaves },
    ]);
    expect(host.textContent.includes(WORDS.leavesEngineScore)).toBe(leaves);
  }
});

/** platform/staff-interface/results#Test with another time limit */
test("a version that changed more than the scoring says what else, and has no button", async () => {
  const { notes, buttons } = await shown([
    {
      ...TEST,
      differences: [
        { kind: "questions", place: "Listening" },
        { kind: "time_limit", place: "Reading" },
      ],
    },
    { ...QUESTION, differences: [{ kind: "responses" }] },
  ]);
  expect(notes.map((said) => said[1])).toEqual([
    WORDS.cannotBeUsed(
      "the questions in Listening and the time limit of Reading",
    ),
    WORDS.cannotBeUsed("the form of its answers"),
  ]);
  expect(buttons).toEqual([undefined, undefined]);
});

/** platform/staff-interface/results#Question worth other points */
test("a question worth other points goes with the test that holds it, which says so", async () => {
  const { host, notes, buttons } = await shown([
    { ...TEST, scoring: [], items: 1 },
    { ...QUESTION, differences: [{ kind: "points" }] },
  ]);
  expect(notes.map((said) => said.slice(1))).toEqual([
    [WORDS.correctedWithIt(1)],
    [WORDS.pointsChanged],
  ]);
  expect(buttons).toEqual([WORDS.rescoreWith(TEST.title), undefined]);
  const leads = [...host.querySelectorAll("a")].filter(
    ({ textContent }) => textContent === WORDS.openQuestions,
  );
  expect(leads.map((lead) => lead.getAttribute("href"))).toEqual([
    "/item-bank/tst_1",
  ]);
});

test("a test that holds an earlier version of a question names the question whose points it counts otherwise", async () => {
  const { notes, buttons } = await shown([
    { ...TEST, items: 0, differences: [{ kind: "points", place: "Planets" }] },
  ]);
  expect(notes.map((said) => said.slice(1))).toEqual([
    [WORDS.cannotBeUsed("the points of Planets")],
  ]);
  expect(buttons).toEqual([undefined]);
});

/** platform/staff-interface/results#Nothing corrected */
test("where nothing was corrected the page says so, and leads who may read it to the test", async () => {
  const leadsTo = (host: HTMLElement) =>
    host.querySelector(".staff-section a")?.getAttribute("href");
  const administrator = await shown([]);
  expect(administrator.host.textContent).toContain(WORDS.noCorrection);
  expect(leadsTo(administrator.host)).toBe("/item-bank/tst_1");
  const other = await shown([], ["results:write"]);
  expect(other.host.textContent).toContain(WORDS.noCorrection);
  expect(leadsTo(other.host)).toBeUndefined();
});
