import type { ExaminationInFull } from "@provatia/platform-client";
import { expect, test } from "vitest";

import { INDONESIAN as EXAMINATIONS } from "../../../../src/locales/examinations/indonesian.ts";
import { INDONESIAN } from "../../../../src/locales/indonesian.ts";
import { LocaleContext } from "../../../../src/locales/localization.tsx";
import { examinationsStrings } from "../../../../src/locales/part-strings.ts";
import { Publication } from "../../../../src/screens/examinations/publication.tsx";
import {
  answerRequests,
  buttonOf,
  press,
  refused,
  showScreen,
} from "../../../support.tsx";
import { DRAFT } from "./support.ts";

const WORDS = EXAMINATIONS.examinations;

/** platform/staff-interface/actions#Examination in Safe Exam Browser without a key */
test("an examination in Safe Exam Browser that lists no key says in Indonesian that it needs one", async () => {
  await examinationsStrings.load("id");
  const examination: ExaminationInFull = {
    ...DRAFT,
    entries: 30,
    candidates_read: "score",
    safe_exam_browser: true,
  };
  answerRequests(() => refused(422, "invalid_request", ["/browser_exam_keys"]));
  const { host } = showScreen(
    <LocaleContext value={{ language: "id", strings: INDONESIAN }}>
      <Publication examination={examination} onPublished={() => undefined} />
    </LocaleContext>,
  );
  press(buttonOf(host, WORDS.publish(30)));
  await expect
    .poll(() => document.activeElement?.textContent)
    .toBe(WORDS.browserExamKeyNeeded);
  expect(host.querySelector("[lang='en']")).toBeNull();
});
