import type { ExaminationInFull } from "@provatia/platform-client";
import { expect, test } from "vitest";

import { ENGLISH as EXAMINATIONS } from "../../../../src/locales/examinations/english.ts";
import { ExaminationScreen } from "../../../../src/screens/examinations/examination.tsx";
import {
  answerRequests,
  buttonOf,
  drawn,
  press,
  settle,
  shownButton,
  showScreen,
} from "../../../support.tsx";
import { DRAFT } from "./support.ts";

const WORDS = EXAMINATIONS.examinations;

/**
 * The draft of the afternoon examination, of 30 entries, which shares 2
 * questions with the morning examination.
 */
const AFTERNOON: ExaminationInFull = {
  ...DRAFT,
  id: "exm_2",
  title: "UTBK, afternoon",
  entries: 30,
  shared_items: [
    {
      examination: "exm_1",
      title: "UTBK, morning",
      same_test: false,
      items: 2,
      titles: ["Kinship", "Tides"],
    },
  ],
};

/** platform/staff-interface/examinations#Afternoon examination about to be published */
test("the page of a draft and the confirmation of its publication name each examination it shares questions with", async () => {
  const asked = answerRequests(() => AFTERNOON);
  const { host } = showScreen(
    <ExaminationScreen
      id="exm_2"
      me={{
        assignments: [],
        roles: ["invigilator"],
        scopes: ["examinations:write"],
      }}
    />,
  );
  const named = WORDS.sharedWith("UTBK, morning", 2);
  await expect.poll(() => host.textContent).toContain(named);

  press(await shownButton(host, WORDS.publish(30)));
  await drawn();

  const dialog = document.querySelector("dialog");
  expect(dialog?.textContent).toContain(`${named}: Kinship; Tides`);
  expect(asked().filter((path) => path.endsWith("/publication"))).toEqual([]);
  settle();
  press(buttonOf(dialog ?? host, WORDS.publish(30)));
  await expect
    .poll(() => asked().filter((path) => path.endsWith("/publication")))
    .toEqual(["/v1/examinations/exm_2/publication"]);
});

/** platform/staff-interface/examinations#Second session about to be published */
test("a second session of a test is named as such, and more questions than are named end in an ellipsis", async () => {
  const [morning] = AFTERNOON.shared_items ?? [];
  if (morning === undefined) {
    throw new Error("the afternoon shares questions");
  }
  answerRequests(() => ({
    ...AFTERNOON,
    shared_items: [
      {
        ...morning,
        title: "Tryout UTBK, session A",
        same_test: true,
        items: 160,
        titles: ["Kinship", "Tides", "Rivers"],
      },
      { ...morning, examination: "exm_0", items: 4 },
    ],
  }));
  const { host } = showScreen(
    <ExaminationScreen
      id="exm_2"
      me={{
        assignments: [],
        roles: ["invigilator"],
        scopes: ["examinations:write"],
      }}
    />,
  );
  const lines = () =>
    [...host.querySelectorAll(`[aria-label="${WORDS.sharedItems}"] li`)].map(
      (line) => line.textContent,
    );
  await expect
    .poll(lines)
    .toEqual([
      "The same test as Tryout UTBK, session A",
      "UTBK, morning: 4 questions: Kinship; Tides; …",
    ]);
});

/** platform/staff-interface/examinations#Questions that many examinations can show */
test.each([
  [19, false],
  [20, true],
])(
  "a draft that shares questions with %i examinations says that they open last: %s",
  async (count, isSaid) => {
    answerRequests(() => ({
      ...AFTERNOON,
      shared_items: Array.from({ length: count }, (_, week) => ({
        examination: `exm_week_${String(week)}`,
        title: `Week ${String(week)}`,
        same_test: true,
        items: 2,
      })),
    }));
    const { host } = showScreen(
      <ExaminationScreen
        id="exm_2"
        me={{
          assignments: [],
          roles: ["invigilator"],
          scopes: ["examinations:write"],
        }}
      />,
    );
    await expect
      .poll(() => host.textContent)
      .toContain(WORDS.sameTestAs(`Week ${String(count - 1)}`));
    expect(host.textContent.includes(WORDS.sharedLatest(20))).toBe(isSaid);
  },
);

test("a draft whose shared questions could not be checked says so", async () => {
  answerRequests(() => ({ ...AFTERNOON, shared_items: undefined }));
  const { host } = showScreen(
    <ExaminationScreen
      id="exm_2"
      me={{
        assignments: [],
        roles: ["invigilator"],
        scopes: ["examinations:write"],
      }}
    />,
  );
  await expect.poll(() => host.textContent).toContain(WORDS.sharedUnchecked);
});
