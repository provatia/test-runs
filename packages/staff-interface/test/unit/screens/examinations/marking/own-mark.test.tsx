/** What a marker does with a mark they gave. */
import type { TakenResponse } from "@provatia/platform-client";
import { afterEach, expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { ENGLISH as EXAMINATIONS } from "../../../../../src/locales/examinations/english.ts";
import { TakenResponseScreen } from "../../../../../src/screens/examinations/marking/taken-response.tsx";
import { shownEnd } from "../../../../../src/time/shown.ts";
import {
  answerRequests,
  keptDrafts,
  press,
  refused,
  shownButton,
  showScreen,
} from "../../../../support.tsx";

const WORDS = EXAMINATIONS.marking;

/** The path of the marking of the examination. */
const MARKING = "/examinations/exm_1/marking";

/** The address of the tests' page. */
const { href } = window.location;

afterEach(() => {
  window.history.replaceState(null, "", href);
});

/** A response that a marker may give from 0 to 20. */
const TAKEN: TakenResponse = {
  id: "rsp_1",
  examination_title: "Astronomy",
  title: "Red planet",
  number: 3,
  kernel_url: "https://kernel.example",
  markup: "",
  stimuli: [],
  responses: {},
  comment_shown: false,
  stands_at_once: false,
  reservation_ends_at: null,
  outcomes: [
    { identifier: "SCORE", base_type: "float", minimum: 0, maximum: 20 },
  ],
};

/** The response its marker gave 1, after another question's. */
const MARKED: TakenResponse = {
  ...TAKEN,
  own_mark: {
    id: "mrk_1",
    marked_by: "stf_1",
    values: { SCORE: 1 },
    ranges: { SCORE: { minimum: 0, maximum: 20 } },
    comment: "Names rust.",
    marked_at: "2027-01-11T02:18:00Z",
  },
  last_mark: {
    response: "rsp_0",
    item: "DRAWING",
    number: 4,
    title: "Orbits",
    values: { SCORE: 3.5 },
    marked_at: "2027-01-11T02:17:00Z",
  },
};

/**
 * The screen of `taken`, whose marker holds another response meanwhile; the
 * platform answers a change of the mark with `answer`.
 */
async function shownTo(
  taken: TakenResponse,
  answer: () => unknown = () => ({ ...MARKED.own_mark, id: "mrk_2" }),
) {
  window.history.replaceState(null, "", "?held=ESSAY%2Frsp_2");
  const changes: unknown[] = [];
  answerRequests((path, body, headers) => {
    if (body !== undefined) {
      changes.push([path, JSON.parse(body), headers.get("If-Match")]);
      return answer();
    }
    return path === "/v1/responses/rsp_1"
      ? changes.length === 0
        ? Response.json(taken, { headers: { ETag: '"mrk_1"' } })
        : refused(404, "not_found")
      : { title: "Astronomy", items: [] };
  });
  const { host } = showScreen(
    <TakenResponseScreen examination="exm_1" item="ESSAY" response="rsp_1" />,
  );
  await expect.poll(() => host.querySelector("[type=submit]")).not.toBeNull();
  return {
    host,
    changes,
    /** What the button that Enter presses says it does. */
    job: () => host.querySelector("[type=submit]")?.firstChild?.textContent,
  };
}

test("a key puts another mark in place of the one given, the button says what it changes, and the response held is shown again", async () => {
  const { host, changes, job } = await shownTo(MARKED);
  expect(host.textContent).toContain(
    WORDS.ownMark("1", shownEnd("2027-01-11T02:18:00Z", "en")),
  );
  expect(host.textContent).toContain(
    WORDS.markBefore("3.5", WORDS.question(4)),
  );
  expect(job()).toBe(WORDS.keepMark("1"));

  await userEvent.keyboard("5");
  expect(job()).toBe(WORDS.changeMark("1", "5"));
  await userEvent.keyboard("{Enter}");
  await expect
    .poll(() => window.location.pathname)
    .toBe(`${MARKING}/ESSAY/rsp_2`);
  expect(changes).toEqual([
    [
      "/v1/responses/rsp_1/own-mark",
      { values: { SCORE: 5 }, comment: "Names rust." },
      '"mrk_1"',
    ],
  ]);
});

test("the mark given stays by a button of its own once something is changed, which is then forgotten", async () => {
  const { host, changes, job } = await shownTo(MARKED);
  await userEvent.keyboard("5");
  expect(job()).toBe(WORDS.changeMark("1", "5"));
  press(await shownButton(host, WORDS.keepMark("1")));
  await expect
    .poll(() => window.location.pathname)
    .toBe(`${MARKING}/ESSAY/rsp_2`);
  expect(keptDrafts()).toEqual([]);
  expect(changes).toEqual([]);
});

test("the mark given stays by Enter while nothing is changed", async () => {
  const { changes, job } = await shownTo(MARKED);
  expect(job()).toBe(WORDS.keepMark("1"));
  await expect
    .poll(async () => {
      // One that comes as soon after the press before as a second is ignored.
      await userEvent.keyboard("{Enter}");
      return window.location.pathname;
    })
    .toBe(`${MARKING}/ESSAY/rsp_2`);
  expect(changes).toEqual([]);
});

test("a comment changed alone is saved under its own name, and one emptied is left out", async () => {
  const { host, changes, job } = await shownTo(MARKED);
  const comment = host.querySelector("textarea");
  expect(comment?.value).toBe("Names rust.");
  await userEvent.fill(comment as Element, "");
  expect(job()).toBe(WORDS.saveComment);
  press(await shownButton(host, WORDS.saveComment + "Enter"));
  await expect
    .poll(() => window.location.pathname)
    .toBe(`${MARKING}/ESSAY/rsp_2`);
  expect(changes).toEqual([
    ["/v1/responses/rsp_1/own-mark", { values: { SCORE: 1 } }, '"mrk_1"'],
  ]);
});

test("a mark that was fixed meanwhile is said to be so above what was entered, which stays", async () => {
  const { host, job } = await shownTo(MARKED, () =>
    refused(409, "mark_stands"),
  );
  await userEvent.keyboard("5{Enter}");
  await expect
    .poll(() => host.querySelector("form [role=alert]")?.textContent)
    .toContain(WORDS.markStands);
  expect(job()).toBe(WORDS.changeMark("1", "5"));
  expect(window.location.pathname).not.toContain(MARKING);
});

test("who decided between two marks finds both beside their own, and no mark is asked for in place of one that counts no more", async () => {
  const ranges = { SCORE: { minimum: 0, maximum: 20 } };
  const marks = [2, 5].map((SCORE) => ({ values: { SCORE }, ranges }));
  const earlier_mark = {
    values: { SCORE: 25 },
    ranges: { SCORE: { minimum: 0, maximum: 30 } },
  };
  const { host } = await shownTo({ ...MARKED, marks, earlier_mark });
  const sections = [...host.querySelectorAll(".staff-rating section")];
  expect(sections.map((section) => section.textContent)).toEqual([
    [
      WORDS.marks,
      WORDS.adjudicationPurpose,
      ...[WORDS.markNumber("1"), "2 of 20", WORDS.markNumber("2"), "5 of 20"],
    ].join(""),
  ]);
});

/** platform/staff-interface/results#Candidate reads the result at once */
test("a mark that stands at once is said to do so before it is recorded, and no earlier one is offered for a change", async () => {
  const { host } = await shownTo({ ...TAKEN, stands_at_once: true });
  expect(host.textContent).toContain(WORDS.standsAtOnce);
  expect(host.querySelector(".staff-lead a")).toBeNull();
});
