import type { ExaminationInFull } from "@provatia/platform-client";
import { expect, test, vi } from "vitest";

import { ENGLISH as ENGLISH_EXAMINATIONS } from "../../../../src/locales/examinations/english.ts";
import { INDONESIAN as EXAMINATIONS } from "../../../../src/locales/examinations/indonesian.ts";
import { ENGLISH } from "../../../../src/locales/english.ts";
import { INDONESIAN } from "../../../../src/locales/indonesian.ts";
import { LocaleContext } from "../../../../src/locales/localization.tsx";
import { examinationsStrings } from "../../../../src/locales/part-strings.ts";
import { Publication } from "../../../../src/screens/examinations/publication.tsx";
import {
  answerRequests,
  buttonOf,
  drawn,
  press,
  refused,
  settle,
  showScreen,
} from "../../../support.tsx";
import { AFTERNOON, DRAFT } from "./support.ts";

const WORDS = EXAMINATIONS.examinations;

/**
 * platform/staff-interface/actions#Examination in Safe Exam Browser without a key
 * platform/staff-interface/actions#Browser Exam Keys of an earlier configuration
 */
test.for([
  [[], WORDS.browserExamKeyNeeded],
  [["d4".repeat(32)], WORDS.browserExamKeysOutdated],
] as const)(
  "an examination in Safe Exam Browser that lists the keys %j says in Indonesian what it needs",
  async ([keys, said]) => {
    await examinationsStrings.load("id");
    const examination: ExaminationInFull = {
      ...DRAFT,
      entries: 30,
      candidates_read: "score",
      safe_exam_browser: true,
      browser_exam_keys: [...keys],
    };
    answerRequests(() =>
      refused(422, "invalid_request", ["/browser_exam_keys"]),
    );
    const { host } = showScreen(
      <LocaleContext value={{ language: "id", strings: INDONESIAN }}>
        <Publication examination={examination} onPublished={() => undefined} />
      </LocaleContext>,
    );
    press(buttonOf(host, WORDS.publish(30)));
    await expect.poll(() => document.activeElement?.textContent).toBe(said);
    expect(host.querySelector("[lang='en']")).toBeNull();
  },
);

/** platform/staff-interface/loading#Publication that takes long */
test("a publication that is confirmed and takes long is said to be under way until it is answered", async () => {
  const { promise, resolve } = Promise.withResolvers<object>();
  answerRequests(() => promise);
  const words = ENGLISH_EXAMINATIONS.examinations;
  const onPublished = vi.fn();
  const { host } = showScreen(
    <Publication
      examination={{ ...AFTERNOON, candidates_read: "score" }}
      onPublished={onPublished}
    />,
  );
  press(buttonOf(host, words.publish(30)));
  await drawn();
  settle();
  press(buttonOf(document.querySelector("dialog") ?? host, words.publish(30)));
  const said = () => host.querySelector("form [role='status']")?.textContent;
  expect(said()).toBe("");
  await expect.poll(said, { timeout: 3000 }).toBe(ENGLISH.underWay);
  resolve({});
  await expect.poll(() => onPublished.mock.calls.length).toBe(1);
  expect(said()).toBe("");
});
