import type {
  CorrectedContent,
  Me,
  RescoredWith,
  Scope,
} from "@provatia/platform-client";
import { expect, onTestFinished, test } from "vitest";
import { page, userEvent } from "vitest/browser";

import { MeContext } from "../../../../../src/api/staff-session.ts";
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

/** Who is signed in, and is told by name who else rescored. */
const ME: Me = {
  id: "stf_1",
  email_address: "budi@example.org",
  display_name: "Budi",
  roles: ["administrator"],
  scopes: [...ADMINISTRATOR],
  assignments: [],
  locale: "en",
  photos_held: false,
};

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
  changes: ["key"],
  leaves_engine_score: false,
  differences: [],
};

/** The same, as the version of the test holds it. */
const HELD = {
  id: QUESTION.id,
  title: QUESTION.title,
  version: QUESTION.version,
  changes: ["key"],
  was_replaced: false,
} as const;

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

/** The rescoring that replaced a version which was used before. */
const TAKEN_BACK = {
  asked_at: "2027-01-10T02:30:00Z",
  asked_by: "Rina Halim",
  reason: "The meeting keeps B",
};

/** How far a rescoring is that has not ended. */
const UNDER_WAY = {
  attempts_rescored: 0,
  attempts_remaining: 3,
  attempts_skipped: 0,
};

/** What the row of a question says whose right answer alone is another. */
const KEY_CHANGED = "Changed: the right answer.";

/** The marks of an essay out of 10 points, which a version halves. */
const HALVED = {
  item: "Essay",
  outcome: "SCORE",
  responses: 12,
  given: { minimum: 0, maximum: 10 },
  gives: { minimum: 0, maximum: 5 },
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
    .toBe(WORDS.changedSince);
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
      KEY_CHANGED,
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

test("the page says before the press, in either language, that released results change, and whose explanation does", async () => {
  const { host } = await shown([QUESTION]);
  expect(host.textContent).toContain(WORDS.rescoreConsequences);
  expect(WORDS.rescoreConsequences).toContain("released results change too");
  expect(INDONESIAN.results.rescoreConsequences).toContain(
    "hasil yang sudah dirilis ikut berubah",
  );
  expect(WORDS.rescoreConsequences).toContain("stays the old one");
  expect(INDONESIAN.results.rescoreConsequences).toContain("masih yang lama");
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
    id: QUESTION.id,
    kind: "item",
    title: QUESTION.title,
    version: 1,
    corrected_at: QUESTION.corrected_at,
    corrected_by: "Rina Halim",
    leaves_engine_score: false,
    differences: [],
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
    [expect.any(String), KEY_CHANGED],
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
  expect(host.textContent).toContain(WORDS.changedMeanwhile);
  expect(host.textContent).not.toContain("/version");
});

/** The examination, rescored with `asked` by a colleague, and another question. */
function rescoredWith(asked: Partial<RescoredWith>) {
  const { id, title } = QUESTION;
  const named = { kind: "item", title, asked_at: TAKEN_BACK.asked_at };
  return {
    ...CLOSED,
    last_rescoring: {
      ended_at: "2027-01-10T02:31:00Z",
      rescored_with: [
        { ...named, id: "itm_2", version: 2, reason: "D", asked_by: "stf_2" },
        { ...named, id, asked_by: "stf_2", ...asked },
      ],
      scores_changed: 2,
      ranks_changed: 0,
      passes_lost: 0,
      passes_gained: 0,
      no_longer_listed: 0,
    },
  };
}

/** What a colleague has done to the question since its dialog was opened. */
const SINCE = {
  annulled: {
    list: [{ ...QUESTION, annulled_here: true }],
    examination: rescoredWith({ reason: "B and C are both right" }),
    row: WORDS.takesPoints,
    cause: WORDS.changed.annulled(
      QUESTION.title,
      "B and C are both right",
      shownMoment(TAKEN_BACK.asked_at, "en"),
      "Rina Halim",
    ),
  },
  "put back": {
    list: [],
    examination: rescoredWith({ version: 4, reason: TAKEN_BACK.reason }),
    row: WORDS.noCorrection,
    cause: WORDS.changed.by.item(
      QUESTION.title,
      4,
      TAKEN_BACK.reason,
      shownMoment(TAKEN_BACK.asked_at, "en"),
      "Rina Halim",
    ),
  },
};

/**
 * platform/staff-interface/results#Everyone given the points while the reason is entered
 * platform/staff-interface/results#Everyone being given the points as the reason is entered
 * platform/staff-interface/results#Question put back while the reason is entered
 */
test.for([
  { what: "annulled", isEnded: true },
  { what: "annulled", isEnded: false },
  { what: "put back", isEnded: true },
] as const)(
  "a question that a colleague has $what since the dialog opened, ended $isEnded, is not rescored, and the page says who, and why",
  async ({ what, isEnded }) => {
    const { list, examination, row, cause } = SINCE[what];
    const sent: string[] = [];
    let isSince = false;
    let readings = isEnded ? 1 : 0;
    answerRequests((path, body) => {
      sent.push(...(body === undefined ? [] : [body]));
      if (path.startsWith("/v1/staff-members")) {
        return { data: [{ id: "stf_2", display_name: "Rina Halim" }] };
      }
      if (path.endsWith("/corrected-content")) {
        return { data: isSince ? list : [QUESTION] };
      }
      if (path !== "/v1/examinations/exm_1") {
        return { data: [] };
      }
      // The first reading since finds it under way, where it has not ended.
      return !isSince
        ? CLOSED
        : readings++ === 0
          ? { ...CLOSED, rescoring: UNDER_WAY }
          : examination;
    });
    const { host } = showScreen(
      <MeContext value={ME}>
        <Rescoring id="exm_1" scopes={ADMINISTRATOR} />
      </MeContext>,
    );
    await expect.poll(() => host.textContent).toContain(QUESTION.title);
    expect(host.textContent).not.toContain(row);
    isSince = true;
    const dialog = await rescoreWith(host, QUESTION.title, "C is right");
    await expect.element(dialog).not.toBeInTheDocument();
    await expect.poll(() => host.textContent).toContain(row);
    const notice = () => host.querySelector('[role="alert"]')?.textContent;
    if (!isEnded) {
      await expect.poll(notice).toContain(WORDS.rescoredBySomebody);
    }
    await expect
      .poll(notice, { timeout: 5000 })
      .toBe(`${WORDS.changedMeanwhile} ${cause} ${WORDS.shownAsNow}`);
    expect(sent).toEqual([]);
  },
);

/** platform/staff-interface/results#Rescoring is of what the list said */
test("a question on a later page of the list is found there, and marks given since keep nothing from being rescored", async () => {
  const sent: string[] = [];
  const asked = answerRequests((path, body) => {
    sent.push(...(body === undefined ? [] : [body]));
    const isRead = asked().filter((each) => each === path).length > 1;
    return path.endsWith("/corrected-content")
      ? { data: [isRead ? TEST : QUESTION], next_cursor: "second" }
      : path.endsWith("?cursor=second")
        ? { data: [{ ...QUESTION, marks_in_other_ranges: [HALVED] }] }
        : CLOSED;
  });
  const { host } = showScreen(<Rescoring id="exm_1" scopes={ADMINISTRATOR} />);
  await expect.poll(() => host.textContent).toContain(QUESTION.title);
  await rescoreWith(host, QUESTION.title, "C is right");
  await expect.poll(() => sent).toHaveLength(1);
  expect(host.textContent).not.toContain(WORDS.changedMeanwhile);
});

/** platform/staff-interface/actions#Rescoring whose answer was lost */
test("a rescoring whose answer was lost is sent again as it was, though the list holds the question no more", async () => {
  const keys: (string | null)[] = [];
  answerRequests((path, body, headers) => {
    if (body !== undefined) {
      keys.push(headers.get("Idempotency-Key"));
      return keys.length === 1
        ? refused(503, "temporarily_unavailable")
        : CLOSED;
    }
    return path.endsWith("/corrected-content")
      ? { data: keys.length === 0 ? [QUESTION] : [] }
      : CLOSED;
  });
  const { host } = showScreen(<Rescoring id="exm_1" scopes={ADMINISTRATOR} />);
  await expect.poll(() => host.textContent).toContain(QUESTION.title);
  const dialog = await rescoreWith(host, QUESTION.title, "C is right");
  await expect.element(dialog.getByRole("alert")).toBeVisible();
  await userEvent.click(dialog.getByRole("button", { name: WORDS.rescore }));
  await expect.poll(() => keys).toHaveLength(2);
  expect(keys[1]).toBe(keys[0]);
  await expect
    .poll(() => location.pathname)
    .toBe("/examinations/exm_1/results");
  expect(host.textContent).not.toContain(WORDS.changedMeanwhile);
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
test("a version worth other points says how many answers were marked out of how many, and that they would be marked again", async () => {
  const style = { ...HALVED, outcome: "STYLE", responses: 1 };
  const { notes } = await shown([
    { ...TEST, items: [HELD], marks_in_other_ranges: [HALVED] },
    { ...QUESTION, id: "itm_2", marks_in_other_ranges: [HALVED, style] },
    { ...QUESTION, marks_in_other_ranges: [] },
  ]);
  const twelve =
    "12 answers were marked out of 10 points, and this version is marked out of 5 points. They would have to be marked again.";
  expect(notes.map((said) => said.slice(1))).toEqual([
    [WORDS.correctedWithIt(1), `Essay: ${twelve}`],
    [
      KEY_CHANGED,
      `SCORE: ${twelve}`,
      "STYLE: 1 answer was marked out of 10 points, and this version is marked out of 5 points. It would have to be marked again.",
    ],
    [KEY_CHANGED],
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
        { kind: "responses", place: "Planets" },
      ],
    },
    { ...QUESTION, differences: [{ kind: "responses" }, { kind: "points" }] },
  ]);
  expect(notes.map((said) => said.at(-1))).toEqual([
    WORDS.cannotBeUsed(
      "the questions in Listening, the time limit of Reading, and the form of the answers of Planets",
    ),
    WORDS.cannotBeUsed("the form of its answers and its points"),
  ]);
  expect(buttons).toEqual([undefined, undefined]);
});

/**
 * platform/staff-interface/results#Question worth other points
 * platform/staff-interface/results#Question about another passage
 */
test.each([
  ["worth other points", "points", WORDS.pointsChanged],
  ["about another passage", "passage", WORDS.passageChanged],
] as const)(
  "a question %s goes with the test that holds it, which says so",
  async (_, kind, said) => {
    const { host, notes, buttons } = await shown([
      { ...TEST, scoring: [], items: [HELD] },
      { ...QUESTION, differences: [{ kind }] },
    ]);
    expect(notes.map((texts) => texts.slice(1))).toEqual([
      [WORDS.correctedWithIt(1)],
      [KEY_CHANGED, said],
    ]);
    expect(buttons).toEqual([WORDS.rescoreWith(TEST.title), undefined]);
    const leads = [...host.querySelectorAll("a")].filter(
      ({ textContent }) => textContent === WORDS.openQuestions,
    );
    expect(leads.map((lead) => lead.getAttribute("href"))).toEqual([
      "/item-bank/tst_1",
    ]);
  },
);

test("a test that holds an earlier version of a question names the question whose points it counts otherwise", async () => {
  const { notes, buttons } = await shown([
    { ...TEST, items: [], differences: [{ kind: "points", place: "Planets" }] },
  ]);
  expect(notes.map((said) => said.slice(1))).toEqual([
    [WORDS.cannotBeUsed("the points of Planets")],
  ]);
  expect(buttons).toEqual([undefined]);
});

/** Where the links of the row of `title` in `host` lead. */
function leadsOf(host: HTMLElement, title: string) {
  const row = [...host.querySelectorAll(".provatia-row")].find((each) =>
    each.querySelector(".provatia-row-title")?.textContent.includes(title),
  );
  return [...(row?.querySelectorAll(".provatia-row-actions a") ?? [])].map(
    (link) => link.getAttribute("href"),
  );
}

/** platform/staff-interface/results#Option reworded and made the right answer */
test("a reworded question says so beside its button, and leads to its page, which gives everyone its points", async () => {
  const changes = ["key", "text"] as const;
  const { host, notes, buttons } = await shown([
    { ...TEST, scoring: [], items: [{ ...HELD, changes }] },
    { ...QUESTION, changes },
    { ...QUESTION, id: "itm_2", title: "Rings", changes: ["explanation"] },
  ]);
  expect(notes.map((said) => said.slice(1))).toEqual([
    [WORDS.correctedWithIt(1), WORDS.answeredBeforeOf("\u201cPlanets\u201d")],
    [
      "Changed: the right answer and its text or options.",
      WORDS.answeredBefore,
    ],
    ["Changed: the explanation."],
  ]);
  expect(buttons).toEqual(
    [TEST.title, "Planets", "Rings"].map((title) => WORDS.rescoreWith(title)),
  );
  expect(leadsOf(host, "Planets")).toEqual(["/item-bank/itm_1"]);
  expect(leadsOf(host, "Rings")).toEqual([]);
  // The page of the question is not for whoever reads no content.
  const other = await shown([{ ...QUESTION, changes }], ["results:write"]);
  expect(leadsOf(other.host, "Planets")).toEqual([]);
});

/** platform/staff-interface/results#Right answer that candidates did not have */
test("a question whose right answer candidates did not have cannot be used, and leads to its page", async () => {
  const { host, notes, buttons } = await shown([
    {
      ...QUESTION,
      changes: ["key", "text"],
      differences: [{ kind: "choice_missing" }],
    },
  ]);
  expect(notes.map((said) => said.slice(1))).toEqual([
    [
      "Changed: the right answer and its text or options.",
      WORDS.answeredBefore,
      WORDS.cannotBeUsed("points for an option that candidates did not have"),
    ],
  ]);
  expect(buttons).toEqual([undefined]);
  expect(leadsOf(host, "Planets")).toEqual(["/item-bank/itm_1"]);
});

/** platform/staff-interface/results#Test that puts a question back */
test("a test says in its row and its dialog which questions it puts back, and counts none as corrected", async () => {
  const replaced = { was_replaced: true, restored_version: 1 };
  const { host, notes } = await shown([
    {
      ...TEST,
      scoring: ["conversion_table"],
      items: [
        HELD,
        { ...HELD, id: "itm_2", title: "Rings", ...replaced },
        { ...HELD, id: "itm_3", title: "Tides", was_replaced: true },
        { ...HELD, id: "itm_4", title: "Lakes", changes: [] },
      ],
    },
  ]);
  const putsBack = WORDS.putsBack("\u201cRings\u201d and \u201cTides\u201d");
  expect(notes.map((said) => said.slice(1))).toEqual([
    [WORDS.correctedWithIt(1), putsBack],
  ]);
  buttonOf(host, WORDS.rescoreWith(TEST.title)).click();
  const dialog = page.getByRole("dialog");
  await expect.element(dialog).toBeVisible();
  settle();
  expect(dialog.element().textContent).toContain(putsBack);
});

/**
 * platform/staff-interface/results#Title alone changed
 * platform/staff-interface/results#Version that a colleague took back
 * platform/staff-interface/results#Question put back to an earlier version
 */
test("a question says that nothing which scores changed, and which earlier version it is again", async () => {
  const { notes } = await shown([
    { ...QUESTION, changes: [] },
    { ...QUESTION, id: "itm_2", restored_version: 1, taken_back: TAKEN_BACK },
    { ...QUESTION, id: "itm_3", restored_version: 1 },
    // Another client of the kernel had it replaced.
    { ...QUESTION, id: "itm_4", taken_back: {} },
  ]);
  expect(notes.map((said) => said.slice(1))).toEqual([
    [WORDS.nothingChanged],
    [
      "This is version 1 again, which a rescoring here has replaced.",
      WORDS.replacedFor(
        TAKEN_BACK.reason,
        shownMoment(TAKEN_BACK.asked_at, "en"),
        TAKEN_BACK.asked_by,
      ),
      KEY_CHANGED,
    ],
    ["This is version 1 again.", KEY_CHANGED],
    [WORDS.wasReplaced, KEY_CHANGED],
  ]);
});

/** platform/staff-interface/results#Question mended after everyone got its points */
test("a question annulled here says in its row and its dialog that a rescoring takes the points back", async () => {
  const mended = {
    ...QUESTION,
    changes: ["key", "text"],
    annulled_here: true,
  } as const;
  const { host, notes } = await shown([
    mended,
    { ...mended, id: "itm_2", differences: [{ kind: "choice_missing" }] },
  ]);
  const changed = WORDS.partsChanged(
    "the right answer and its text or options",
  );
  expect(notes[0]?.slice(1)).toEqual([changed, WORDS.takesPoints]);
  expect(notes[1]?.slice(1, 3)).toEqual([changed, WORDS.annulled]);
  expect(leadsOf(host, QUESTION.title)).toEqual([]);
  buttonOf(host, WORDS.rescoreWith(QUESTION.title)).click();
  const dialog = page.getByRole("dialog");
  await expect.element(dialog).toBeVisible();
  settle();
  expect(dialog.element().textContent).toContain(WORDS.takesPoints);
});

const AUTHOR = [...ADMINISTRATOR, "content:write"] as const;

const EXAMINATIONS_WORDS = EXAMINATIONS.examinations;

/** A corrected passage that no version of the test holds yet. */
const PASSAGE: CorrectedContent = {
  ...QUESTION,
  id: "stm_1",
  kind: "stimulus",
  title: "Moons",
  version: 2,
  differences: [{ kind: "passage" }],
};

/** The version of the test that holds it, and nothing else that is new. */
const WITH_PASSAGE: CorrectedContent = {
  id: "tst_1",
  kind: "test",
  title: "TOEFL ITP Level 1",
  version: 2,
  corrected_at: "2027-01-09T07:20:00Z",
  items: [],
  passages: ["Moons"],
  leaves_engine_score: false,
  differences: [],
};

/**
 * The page of rescoring of an open examination, a passage of whose test was
 * corrected, beside `others`, and the paths and the bodies it sends. Once the
 * next version of the test is stored, `stored` stands in the place of the
 * passage.
 */
async function open(
  others: readonly CorrectedContent[] = [],
  stored = WITH_PASSAGE,
  scopes: readonly Scope[] = AUTHOR,
) {
  const sent: unknown[] = [];
  let isStored = false;
  history.replaceState(null, "", "/examinations/exm_1/results/rescoring");
  onTestFinished(() => history.replaceState(null, "", "/"));
  answerRequests((path, body) => {
    if (body !== undefined) {
      sent.push([path, JSON.parse(body)]);
    }
    if (path.endsWith("/corrected-content")) {
      return { data: [isStored ? stored : PASSAGE, ...others] };
    }
    if (path === "/v1/tests/tst_1/assembly") {
      return { id: "tst_1", version: 1, assembly: { parts: [] } };
    }
    if (path === "/v1/tests/tst_1/versions") {
      isStored = true;
      return { id: "tst_1", version: 2 };
    }
    return { ...CLOSED, state: "published" };
  });
  const { host } = showScreen(<Rescoring id="exm_1" scopes={scopes} />);
  await expect.poll(() => host.textContent).toContain(PASSAGE.title);
  return { host, sent };
}

/** The request that stores the test's next version. */
const NEXT = ["/v1/tests/tst_1/versions", { parts: [] }];

/** platform/staff-interface/results#Passage corrected in an open examination */
test("one button stores the test with the corrected passage and asks why, saying who reads it", async () => {
  const { host, sent } = await open();
  expect(host.textContent).toContain(WORDS.correctedPassage);
  expect(host.textContent).toContain(WORDS.passageReaches);
  buttonOf(host, WORDS.usePassageOf(PASSAGE.title)).click();

  const name = WORDS.asking.ofPassages("\u201cMoons\u201d");
  const dialog = page.getByRole("dialog", { name });
  await expect.element(dialog).toBeVisible();
  settle();
  expect(sent).toEqual([NEXT]);
  expect(dialog.element().textContent).toContain(WORDS.passageReaches);
  await userEvent.fill(
    dialog.getByRole("textbox", { name: WORDS.reason }),
    "Two moons, and not one",
  );
  await userEvent.click(dialog.getByRole("button", { name: WORDS.usePassage }));

  await expect
    .poll(() => location.pathname)
    .toBe("/examinations/exm_1/results");
  expect(sent).toEqual([
    NEXT,
    [
      "/v1/examinations/exm_1/rescoring",
      { test_version: 2, reason: "Two moons, and not one" },
    ],
  ]);
});

/** platform/staff-interface/results#Passage left half-way */
test("once the test holds the passage its row names it and has its own button", async () => {
  const { host, sent } = await open([], { ...WITH_PASSAGE, items: [HELD] });
  buttonOf(host, WORDS.usePassageOf(PASSAGE.title)).click();

  // The test brings a corrected question too, so that scores may change.
  const name = WORDS.asking.title(WITH_PASSAGE.title);
  const dialog = page.getByRole("dialog", { name });
  await expect.element(dialog).toBeVisible();
  settle();
  const brought = [
    WORDS.correctedWithIt(1),
    WORDS.correctedPassages("\u201cMoons\u201d"),
  ];
  for (const said of brought) {
    expect(dialog.element().textContent).toContain(said);
  }
  await userEvent.click(
    dialog.getByRole("button", { name: ENGLISH.cancel, exact: true }),
  );

  await expect
    .poll(() =>
      [...host.querySelectorAll(".provatia-row-note p")].map(
        ({ textContent }) => textContent,
      ),
    )
    .toEqual([
      `${WORDS.correctedTest} \u00b7 ${shownMoment(WITH_PASSAGE.corrected_at, "en")}`,
      ...brought,
    ]);
  buttonOf(host, WORDS.rescoreWith(WITH_PASSAGE.title));
  expect(sent).toEqual([NEXT]);
});

/** platform/staff-interface/results#Picture of the instructions */
test.for([
  [
    "alone",
    { ...WITH_PASSAGE, passages: [], other_files: true },
    WORDS.asking.title(WITH_PASSAGE.title),
  ],
  [
    "and a corrected passage",
    { ...WITH_PASSAGE, other_files: true },
    WORDS.asking.ofPassages("\u201cMoons\u201d"),
  ],
] as const)(
  "a test that brings another picture of its instructions %s says so in its row and before the press",
  async ([, content, name]) => {
    const { host } = await shown([content]);
    expect(host.textContent).toContain(WORDS.otherFiles);
    buttonOf(host, WORDS.rescoreWith(WITH_PASSAGE.title)).click();
    const dialog = page.getByRole("dialog", { name });
    await expect.element(dialog).toBeVisible();
    expect(dialog.element().textContent).toContain(WORDS.otherFiles);
  },
);

/** platform/staff-interface/results#Question corrected beside its passage */
test.for([
  ["that waits for the test", PASSAGE],
  ["that the test holds", WITH_PASSAGE],
] as const)(
  "whoever takes a question alone is told of a corrected passage %s",
  async ([, passage]) => {
    const { host } = await shown([passage, QUESTION]);
    buttonOf(host, WORDS.rescoreWith(QUESTION.title)).click();
    const name = WORDS.asking.title(QUESTION.title);
    const dialog = page.getByRole("dialog", { name });
    await expect.element(dialog).toBeVisible();
    expect(dialog.element().textContent).toContain(
      WORDS.asking.withoutPassages("\u201cMoons\u201d"),
    );
  },
);

/** platform/staff-interface/results#Passage read by an administrator who is no author */
test("an administrator who writes no content is told who puts the passage into the test", async () => {
  const { host } = await open([], WITH_PASSAGE, ADMINISTRATOR);
  expect(host.querySelector(".provatia-row button")).toBeNull();
  expect(host.textContent).toContain(EXAMINATIONS_WORDS.authorCorrects);
});

/** platform/staff-interface/results#Pass mark taken out */
test("a test without its pass mark says how everyone passes, and not that a score of another name is gone", async () => {
  const gone = (place: string): CorrectedContent => ({
    ...TEST,
    id: `tst_${place}`,
    scoring: ["pass_mark"],
    differences: [{ kind: "outcome_missing", place }],
  });
  const { notes, buttons } = await shown([gone("PASS"), gone("LISTENING")]);
  expect(notes.map((said) => said.slice(1))).toEqual([
    [WORDS.cannotBeUsed("its pass mark, which is gone"), WORDS.everyonePasses],
    [WORDS.cannotBeUsed("the score LISTENING, which is gone")],
  ]);
  expect(buttons).toEqual([undefined, undefined]);
});

/** platform/staff-interface/results#Question taken out of a question set */
test("a changed question set says that the open examination goes on without it, and leads to another like it", async () => {
  const set: CorrectedContent = {
    ...PASSAGE,
    id: "sec_1",
    kind: "section",
    title: "Rings",
    differences: [{ kind: "questions" }],
  };
  const { host } = await open([set], WITH_PASSAGE, [
    ...AUTHOR,
    "examinations:write",
  ]);
  for (const said of [
    WORDS.correctedSet,
    WORDS.cannotBeUsed("its questions"),
    WORDS.goesOnWithEarlier,
  ]) {
    expect(host.textContent).toContain(said);
  }
  expect(linkTo(host, "/examinations/new?like=exm_1")).toBe(
    EXAMINATIONS_WORDS.makeLike,
  );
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
