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
  showScreen,
} from "../../../support.tsx";
import { DRAFT } from "./support.ts";

const WORDS = EXAMINATIONS.examinations;

/**
 * The draft of the afternoon examination, of 30 entries, which shares 2
 * questions it does not share on purpose with the morning examination.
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
      items: 2,
      qti_identifiers: ["q1", "q7"],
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

  press(buttonOf(host, WORDS.publish(30)));
  await drawn();

  const dialog = document.querySelector("dialog");
  expect(dialog?.textContent).toContain(`${named}: q1 q7`);
  expect(asked().filter((path) => path.endsWith("/publication"))).toEqual([]);
  settle();
  press(buttonOf(dialog ?? host, WORDS.publish(30)));
  await expect
    .poll(() => asked().filter((path) => path.endsWith("/publication")))
    .toEqual(["/v1/examinations/exm_2/publication"]);
});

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
