import type {
  ExaminationInFull,
  ObservationCounts,
} from "@provatia/platform-client";
import { expect, onTestFinished, test, vi } from "vitest";
import { page } from "vitest/browser";

import { ENGLISH } from "../../../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../../../src/locales/examinations/english.ts";
import { ExaminationScreen } from "../../../../src/screens/examinations/examination.tsx";
import { shownClock } from "../../../../src/time/shown.ts";
import {
  answerRequests,
  press,
  refused,
  settle,
  shownButton,
  showScreen,
} from "../../../support.tsx";
import {
  cutOffEntry,
  DRAFT,
  EMPTY_ROOM,
  pausedSince,
  roomWith,
  testOrNothing,
} from "./support.ts";

const WORDS = EXAMINATIONS.examinations;

/** The counts of an examination that nobody has open. */
const NOBODY: ObservationCounts = {
  ...EMPTY_ROOM,
  absent: 7,
  still_to_come: 4,
  completed: 7,
  may_start_again: 2,
  withdrawn: 1,
};

/** 3 candidates in a room that opens long after the others. */
const LATER = roomWith("Lab 3", 3, {
  opens_at: "2099-01-11T13:00:00Z",
  closes_at: "2099-01-11T14:00:00Z",
});

/** Since when nothing was heard of the one without a connection. */
const SINCE = "2026-01-11T08:17:00Z";

/** Asks to close an examination whose counts `answer` gives. */
async function askToClose(answer: () => unknown): Promise<HTMLElement> {
  answerRequests((path) =>
    path.endsWith("/observation/counts")
      ? answer()
      : path.includes("standing=cut_off")
        ? { data: [cutOffEntry("Budi", SINCE)] }
        : path.includes("standing=suspended")
          ? { data: [pausedSince("Citra", SINCE)] }
          : {
              ...DRAFT,
              state: "published",
              opens_at: "2026-01-11T08:00:00Z",
              closes_at: "2099-01-11T14:00:00Z",
              entries: 55,
              rooms: [roomWith("Lab 1", 52), LATER],
            },
  );
  const { host } = showScreen(
    <ExaminationScreen
      id="exm_1"
      me={{
        assignments: [],
        roles: ["administrator"],
        scopes: ["examinations:write", "invigilation:read"],
      }}
    />,
  );
  press(await shownButton(host, ENGLISH.more));
  press(await shownButton(host, WORDS.close));
  const dialog = page.getByRole("alertdialog");
  await expect.element(dialog).toBeVisible();
  return dialog.element() as HTMLElement;
}

/**
 * platform/staff-interface/actions#Closing while candidates write
 * platform/staff-interface/actions#Closing before every result is chosen
 * platform/staff-interface/invigilation#Close while one has no connection
 * platform/staff-interface/invigilation#One without a connection who is paused
 */
test("the close says for how many it ends the examination, as they are while it is asked about", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  onTestFinished(() => {
    vi.useRealTimers();
  });
  let counts = {
    ...EMPTY_ROOM,
    writing: 36,
    on_break: 1,
    cut_off: 1,
    awaiting_engine: 1,
    suspended: 1,
    waiting: 3,
    waiting_to_go_on: 1,
    absent: 3,
  };
  const dialog = await askToClose(() => counts);
  const said = () => dialog.querySelector("[role=status]")?.textContent;
  await expect
    .poll(said)
    .toBe(`${WORDS.closeEnds(41)} ${WORDS.closeKeepsOut(5)}`);
  expect(dialog.textContent).toContain(WORDS.closeConsequences);
  const lost = EXAMINATIONS.invigilation.unsaved.of(2, shownClock(SINCE, "en"));
  await expect.poll(() => dialog.textContent).toContain(lost);

  counts = NOBODY;
  await vi.advanceTimersByTimeAsync(5_000);
  await expect
    .poll(said)
    .toBe(`${WORDS.closeEnds(0)} ${WORDS.closeKeepsOut(9)}`);
  expect(dialog.textContent).not.toContain(lost);

  counts = { ...EMPTY_ROOM, completed: 7, may_cancel_result: 2 };
  await vi.advanceTimersByTimeAsync(5_000);
  await expect
    .poll(said)
    .toBe(
      `${WORDS.closeEnds(0)} ${WORDS.closeKeepsOut(3)} ${WORDS.closeKeepsResults(2)}`,
    );
});

/** platform/staff-interface/actions#Draft published and closed while its deletion is asked about */
test("a draft that a colleague publishes and closes while its deletion is asked about is kept, and shown closed", async () => {
  let state: ExaminationInFull["state"] = "draft";
  answerRequests((path, _, headers) => {
    if (path !== "/v1/examinations/exm_1") {
      return testOrNothing(path);
    }
    const tag = JSON.stringify(state);
    const read = headers.get("if-match") ?? tag;
    return read === tag
      ? Response.json({ ...DRAFT, state }, { headers: { ETag: tag } })
      : refused(412, "precondition_failed");
  });
  const { host } = showScreen(
    <ExaminationScreen
      id="exm_1"
      me={{
        assignments: [],
        roles: ["administrator"],
        scopes: ["examinations:write", "records:delete"],
      }}
    />,
  );
  press(await shownButton(host, ENGLISH.more));
  press(await shownButton(host, WORDS.delete));
  const dialog = page.getByRole("alertdialog");
  await expect.element(dialog).toBeVisible();
  state = "closed";
  settle();
  await dialog.getByRole("button", { name: WORDS.delete }).click();

  await expect
    .poll(() => host.textContent)
    .toContain(ENGLISH.problems.examination_changed);
  expect(host.textContent).toContain(WORDS.stages.done);
});

/** platform/staff-interface/actions#Candidates entered while the deletion of a draft is asked about */
test("a draft in which candidates are entered while its deletion is asked about is kept until that is confirmed", async () => {
  let entries = 0;
  const sent: string[] = [];
  answerRequests((path, _, headers) => {
    if (headers.has("if-match")) {
      sent.push(path);
      return new Response(null, { status: 204 });
    }
    return path === "/v1/examinations/exm_1"
      ? Response.json({ ...DRAFT, entries }, { headers: { ETag: '"1"' } })
      : testOrNothing(path);
  });
  const { host } = showScreen(
    <ExaminationScreen
      id="exm_1"
      me={{
        assignments: [],
        roles: ["administrator"],
        scopes: ["examinations:write"],
      }}
    />,
  );
  press(await shownButton(host, ENGLISH.more));
  press(await shownButton(host, WORDS.delete));
  const dialog = page.getByRole("alertdialog");
  const confirm = dialog.getByRole("button", { name: WORDS.delete });
  await expect.element(dialog).toBeVisible();
  const said = () => dialog.element().textContent;
  expect(said()).toContain(WORDS.deleteDraftConsequences(0));
  entries = 302;
  settle();
  await confirm.click();

  await expect.poll(said).toContain(WORDS.deleteDraftConsequences(302));
  expect(said()).toContain(ENGLISH.changedSince);
  expect(sent).toEqual([]);
  settle();
  await confirm.click();
  await expect.poll(() => sent).toEqual(["/v1/examinations/exm_1"]);
});

/** platform/staff-interface/actions#Results released while a deletion is asked about */
test("a closed examination of which results are released while its deletion is asked about is kept, and asked about with their score reports", async () => {
  let issued = 0;
  const sent: string[] = [];
  answerRequests((path, _, headers) => {
    const tag = `"${issued}"`;
    if (headers.has("if-match")) {
      if (headers.get("if-match") !== tag) {
        return refused(412, "precondition_failed");
      }
      sent.push(path);
      return new Response(null, { status: 204 });
    }
    return path === "/v1/examinations/exm_1"
      ? Response.json(
          { ...DRAFT, state: "closed", score_reports_issued: issued },
          { headers: { ETag: tag } },
        )
      : { data: [] };
  });
  const { host } = showScreen(
    <ExaminationScreen
      id="exm_1"
      me={{
        assignments: [],
        roles: ["administrator"],
        scopes: ["records:delete"],
      }}
    />,
  );
  const ask = async () => {
    press(await shownButton(host, ENGLISH.more));
    press(await shownButton(host, WORDS.delete));
    await expect.element(page.getByRole("alertdialog")).toBeVisible();
    settle();
  };
  const dialog = page.getByRole("alertdialog");
  await ask();
  issued = 2;
  await dialog.getByRole("button", { name: WORDS.delete }).click();

  await expect
    .poll(() => host.textContent)
    .toContain(ENGLISH.problems.examination_changed);
  expect(sent).toEqual([]);
  settle();
  await ask();
  expect(dialog.element().textContent).toContain(WORDS.deleteReports(2));
  await dialog.getByRole("button", { name: WORDS.delete }).click();
  await expect.poll(() => sent).toEqual(["/v1/examinations/exm_1"]);
});

test("the close says whom it ends the examination for while they are not counted", async () => {
  const dialog = await askToClose(() =>
    refused(503, "temporarily_unavailable"),
  );
  await shownButton(dialog, WORDS.close);
  expect(dialog.querySelector("[role=status]")?.textContent).toBe(
    WORDS.closeEnds(undefined),
  );
});

/**
 * The page of an examination whose last start has passed, of which `held` and
 * `counts` hold, for an administrator, or one `assigned` to a room of it.
 */
function afterTheLastStart(
  held: Partial<ExaminationInFull>,
  counts: Partial<ObservationCounts>,
  assigned?: string,
) {
  const asked = answerRequests((path) =>
    path.endsWith("/observation/counts")
      ? { ...EMPTY_ROOM, ...counts }
      : {
          ...DRAFT,
          state: "published",
          opens_at: "2026-01-11T08:00:00Z",
          closes_at: "2026-01-11T10:00:00Z",
          entries: 12,
          codes_used: true,
          ...held,
        },
  );
  const { host } = showScreen(
    <ExaminationScreen
      id="exm_1"
      me={{
        assignments:
          assigned === undefined
            ? []
            : [{ examination: "exm_1", room: assigned }],
        roles: [assigned === undefined ? "administrator" : "invigilator"],
        scopes: ["examinations:write", "invigilation:read", "results:read"],
      }}
    />,
  );
  /** The filled buttons and links, each with where it leads. */
  const filled = () =>
    [...host.querySelectorAll<HTMLElement>('[data-variant="primary"]')].map(
      (each) => [each.textContent, each.getAttribute("href")],
    );
  return { host, asked, filled };
}

/** platform/staff-interface/examinations#Practice test without a time limit */
test("once nobody can start it, an examination that no time ends says who keeps it open, and is closed from there", async () => {
  const { host, asked, filled } = afterTheLastStart(
    {},
    { writing: 1, awaiting_engine: 1 },
  );
  await expect.poll(filled).toEqual([[WORDS.close, null]]);
  expect(host.textContent).toContain(WORDS.startsNobody);
  expect(host.textContent).toContain(WORDS.stillTaking(2, true));
  expect(host.textContent).not.toContain(WORDS.enterAlone);

  press(await shownButton(host, WORDS.close));
  const dialog = page.getByRole("alertdialog");
  await expect
    .poll(() => dialog.element().textContent)
    .toContain(WORDS.closeEnds(2));
  settle();
  await dialog.getByRole("button", { name: WORDS.close }).click();
  await expect.poll(asked).toContain("/v1/examinations/exm_1/close");
});

/** platform/staff-interface/examinations#Last candidates of a timed test */
test.for([
  ["a time of their own", {}, { writing: 2, longest_remaining_seconds: 1_200 }],
  ["one end for everyone", { ends_at: "2099-01-11T11:00:00Z" }, { writing: 2 }],
  ["a time that is paused", {}, { suspended: 1 }],
  ["to be admitted elsewhere", {}, { waiting: 1, waiting_to_go_on: 1 }],
] as const)(
  "once nobody can start it, an examination whose candidates have %s leads to its invigilation",
  async ([, held, counts]) => {
    const { host, filled } = afterTheLastStart(held, counts);
    await expect
      .poll(filled)
      .toEqual([
        [
          WORDS.openInvigilation,
          expect.stringContaining("/examinations/exm_1/invigilation"),
        ],
      ]);
    const count = "writing" in counts ? 2 : 1;
    expect(host.textContent).toContain(WORDS.stillTaking(count, false));
  },
);

test("whoever may not close an examination that no time ends is led to its invigilation", async () => {
  const { host, filled } = afterTheLastStart(
    { covers_every_entry: false, rooms: [roomWith("Lab 1", 12)] },
    { cut_off: 1 },
    "Lab 1",
  );
  await expect
    .poll(() => filled().map(([text]) => text))
    .toEqual([WORDS.openInvigilation]);
  expect(host.textContent).toContain(WORDS.stillTaking(1, true));
});

/** platform/staff-interface/examinations#End for everyone on the page */
test("the page of an examination says when everyone stops, until its close", async () => {
  const end = { ends_at: "2099-01-11T11:00:00Z" };
  const { host } = afterTheLastStart(
    { ...end, closes_at: "2099-01-11T10:00:00Z" },
    {},
  );
  const said = /Everyone stops .+, finished or not\./;
  await expect.poll(() => host.textContent).toMatch(said);
  expect(host.textContent).toContain("Open until");

  const closed = afterTheLastStart({ ...end, state: "closed" }, {});
  await expect.poll(() => closed.host.textContent).toContain(WORDS.stages.done);
  expect(closed.host.textContent).not.toMatch(said);
});
