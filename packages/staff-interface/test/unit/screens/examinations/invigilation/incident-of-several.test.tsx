/** What happened to a room, or to the whole examination, written down once. */
import { beforeEach, expect, onTestFinished, test } from "vitest";
import { page, userEvent } from "vitest/browser";

import { ENGLISH as EXAMINATIONS } from "../../../../../src/locales/examinations/english.ts";
import { IncidentOfSeveral } from "../../../../../src/screens/examinations/invigilation/incident-of-several.tsx";
import { answerRequests, showScreen } from "../../../../support.tsx";

const WORDS = EXAMINATIONS.incidents;

/** What was asked to be recorded, by the path. */
let recorded: (readonly [string, unknown])[] = [];

beforeEach(() => {
  recorded = [];
});

/**
 * Shows the page at the query `query` to somebody who covers `rooms`, or
 * every entry of an examination of these.
 */
function showPage(
  query: string,
  rooms: readonly string[],
  coversEvery: boolean,
): HTMLElement {
  const address = window.location.href;
  window.history.replaceState(null, "", query);
  onTestFinished(() => {
    window.history.replaceState(null, "", address);
  });
  answerRequests((path, body) => {
    if (body !== undefined) {
      recorded.push([path, JSON.parse(body)]);
      return { id: "inc_1" };
    }
    return {
      id: "exm_1",
      title: "Planets",
      state: "published",
      covers_every_entry: coversEvery,
      rooms: rooms.map((name) => ({ name, entries: 1, without_attempt: 0 })),
    };
  });
  return showScreen(<IncidentOfSeveral id="exm_1" />).host;
}

/** Writes `text` and presses the button that records it. */
async function write(text: string): Promise<void> {
  await userEvent.fill(page.getByLabelText(WORDS.text), text);
  await userEvent.click(page.getByRole("button", { name: WORDS.record }));
}

const PATH = "/v1/examinations/exm_1/incidents";

/** platform/staff-interface/invigilation#Power cut written down for a room */
test("the room of the address is chosen, and the whole examination is a choice", async () => {
  showPage("?room=Lab+2", ["Lab 2", "Lab 3"], true);
  const whom = page.getByLabelText(WORDS.whom);
  await expect.element(whom).toHaveValue("Lab 2");
  await expect.element(page.getByText(WORDS.purposeOfSeveral)).toBeVisible();

  await write("Power cut");

  await expect
    .poll(() => recorded)
    .toEqual([[PATH, { text: "Power cut", room: "Lab 2" }]]);
});

test("what happened in the whole examination names no room", async () => {
  showPage("?", ["Lab 2", "Lab 3"], true);
  const whom = page.getByLabelText(WORDS.whom);
  await expect.element(whom).toHaveDisplayValue(WORDS.wholeExamination);

  await write("Fire alarm");

  await expect.poll(() => recorded).toEqual([[PATH, { text: "Fire alarm" }]]);
});

/** platform/staff-interface/invigilation#Two rooms, and none chosen */
test("whoever is assigned to two rooms chooses one of them", async () => {
  const host = showPage("?", ["Lab 2", "Lab 3"], false);
  const whom = page.getByLabelText(WORDS.whom);
  await expect.element(whom).toHaveDisplayValue(EXAMINATIONS.moves.chooseRoom);

  await write("Power cut");

  await expect.element(page.getByText(WORDS.rules["/room"])).toBeVisible();
  expect(recorded).toEqual([]);
  expect(host.textContent).not.toContain(WORDS.wholeExamination);
  await userEvent.selectOptions(whom, "Lab 3");
  await userEvent.click(page.getByRole("button", { name: WORDS.record }));
  await expect
    .poll(() => recorded)
    .toEqual([[PATH, { text: "Power cut", room: "Lab 3" }]]);
});

test("whoever is assigned to one room reads which, and chooses none", async () => {
  const host = showPage("?", ["Lab 2"], false);
  await expect.element(page.getByText("Lab 2")).toBeVisible();
  expect(host.querySelector("select")).toBeNull();

  await write("Power cut");

  await expect
    .poll(() => recorded)
    .toEqual([[PATH, { text: "Power cut", room: "Lab 2" }]]);
});
