import type { ExaminationInFull } from "@provatia/platform-client";
import { expect, test } from "vitest";

import { ENGLISH as EXAMINATIONS } from "../../../../src/locales/examinations/english.ts";
import { ExaminationScreen } from "../../../../src/screens/examinations/examination.tsx";
import { shownEnd } from "../../../../src/time/shown.ts";
import {
  answerRequests,
  buttonOf,
  press,
  showScreen,
} from "../../../support.tsx";
import { DRAFT } from "./support.ts";

const WORDS = EXAMINATIONS.examinations;

const END = "2027-01-11T11:00:00Z";
const LATER = "2027-01-11T11:15:00Z";

/** The draft that ends at 11:00, before the breaks of 1 entry may be over. */
const ENDING: ExaminationInFull = {
  ...DRAFT,
  ends_at: END,
  break_minutes: 15,
  unfit_breaks: { entries: 1, finishes_at: LATER },
};

/** The page of the examination `read` gives, told whether it was changed. */
function shown(read: (isChanged: boolean) => ExaminationInFull) {
  const changes: unknown[] = [];
  answerRequests((path, body) => {
    if (body !== undefined && path === "/v1/examinations/exm_1") {
      changes.push(JSON.parse(body));
    }
    return read(changes.length > 0);
  });
  const { host } = showScreen(
    <ExaminationScreen
      id="exm_1"
      me={{
        assignments: [],
        roles: ["invigilator"],
        scopes: ["examinations:write"],
      }}
    />,
  );
  return { host, changes };
}

/** platform/staff-interface/examinations#Later end taken */
test("staff told of a break that may not fit take the later end offered, and are told no more", async () => {
  const { host, changes } = shown((isChanged) =>
    isChanged
      ? { ...ENDING, ends_at: LATER, unfit_breaks: { entries: 0 } }
      : ENDING,
  );
  const told = WORDS.breaksUnfit(1, shownEnd(END, "en"));
  const later = shownEnd(LATER, "en");
  await expect.poll(() => host.textContent).toContain(told);
  expect(host.textContent).toContain(WORDS.breaksFitBy(later));

  press(buttonOf(host, WORDS.endLater(later)));

  await expect.poll(() => host.textContent).not.toContain(told);
  expect(changes).toEqual([{ ends_at: "2027-01-11T11:15:00.000Z" }]);
});

test("an end within a minute is offered as the minute after it", async () => {
  const { host } = shown(() => ({
    ...ENDING,
    unfit_breaks: { entries: 1, finishes_at: "2027-01-11T11:14:30Z" },
  }));
  await expect
    .poll(() => host.textContent)
    .toContain(WORDS.breaksFitBy(shownEnd(LATER, "en")));
});

test("breaks without a limit are told without an end that would do, and with the way to limit them", async () => {
  const { host } = shown(() => ({
    ...DRAFT,
    ends_at: END,
    unfit_breaks: { entries: 2 },
  }));
  await expect.poll(() => host.textContent).toContain(WORDS.breaksWithoutEnd);
  expect(host.querySelector('a[href$="/exm_1/settings"]')).not.toBeNull();
});

test("a draft whose breaks could not be checked says so, and one without an end says nothing of them", async () => {
  const { host } = shown(() => ({ ...DRAFT, ends_at: END }));
  await expect.poll(() => host.textContent).toContain(WORDS.breaksUnchecked);

  const other = shown(() => ({ ...DRAFT, entries: 30 }));
  await expect
    .poll(() => other.host.textContent)
    .toContain(WORDS.publicationPurpose);
  expect(other.host.textContent).not.toContain(WORDS.breaksUnchecked);
});
