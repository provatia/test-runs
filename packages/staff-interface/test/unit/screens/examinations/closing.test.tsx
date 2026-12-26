import type { ObservationCounts } from "@provatia/platform-client";
import { expect, onTestFinished, test, vi } from "vitest";

import { ENGLISH } from "../../../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../../../src/locales/examinations/english.ts";
import { ExaminationScreen } from "../../../../src/screens/examinations/examination.tsx";
import {
  answerRequests,
  press,
  refused,
  shownButton,
  showScreen,
} from "../../../support.tsx";
import { DRAFT } from "./support.ts";

const WORDS = EXAMINATIONS.examinations;

/** The counts of an examination that nobody has open. */
const NOBODY: ObservationCounts = {
  waiting: 2,
  suspended: 0,
  on_break: 0,
  writing: 0,
  not_started: 3,
  absent: 4,
  refused: 0,
  completed: 5,
  withdrawn: 1,
  examination_suspended: false,
  timed_units: [],
};

/** Asks to close an examination whose counts `answer` gives. */
async function askToClose(answer: () => unknown): Promise<HTMLElement> {
  answerRequests((path) =>
    path.endsWith("/observation/counts")
      ? answer()
      : { ...DRAFT, state: "published", entries: 55 },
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
  const dialog = document.querySelector<HTMLElement>("[role=alertdialog]");
  if (dialog === null) {
    throw new Error("nothing asks whether to close it");
  }
  return dialog;
}

/** platform/staff-interface/actions#Closing while candidates write */
test("the close says for how many it ends the examination, as they are while it is asked about", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  onTestFinished(() => {
    vi.useRealTimers();
  });
  let counts = { ...NOBODY, writing: 38, on_break: 1, suspended: 1 };
  const dialog = await askToClose(() => counts);
  const said = () => dialog.querySelector("[role=status]")?.textContent;
  await expect.poll(said).toBe(WORDS.closeEnds(40));
  expect(dialog.textContent).toContain(WORDS.closeConsequences);

  counts = NOBODY;
  await vi.advanceTimersByTimeAsync(5_000);
  await expect.poll(said).toBe(WORDS.closeEnds(0));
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
