import { voiceOverTest } from "@guidepup/playwright";
import { expect, mergeTests } from "@playwright/test";
import { expectSpoken } from "@provatia/browser-testing/voice-over";
import { enter } from "@provatia/platform-testing/candidates";
import { reach } from "@provatia/platform-testing/screen-check";

import { ENGLISH as EXAMINATIONS } from "../../src/locales/examinations/english.ts";
import {
  administratorTest,
  importMarkedPackage,
  publishedExamination,
} from "../screens/support.ts";

const test = mergeTests(administratorTest, voiceOverTest);

/** platform/staff-interface/accessibility#Admission by keyboard */
test("VoiceOver says the name of a waiting candidate, whom an invigilator admits with the keyboard", async ({
  page,
  baseURL,
  voiceOver,
}) => {
  const words = EXAMINATIONS.invigilation;
  const { id, codes } = await publishedExamination(
    await importMarkedPackage(),
    1,
  );
  const [code] = codes;
  if (code?.name === undefined || code.reference === undefined) {
    throw new Error("the examination has no entry of a named candidate");
  }
  const { name, reference } = code;
  await enter(baseURL ?? "", code.access_code);
  await page.goto(`/examinations/${id}/invigilation`);
  const admit = page.getByRole("button", {
    name: words.forCandidate(words.admit, name, reference),
  });
  await admit.waitFor();
  await voiceOver.navigateToWebContent();

  await reach(page, admit);
  await expectSpoken(words.forCandidate(words.admit, name, reference));
  await voiceOver.press("Space", { capture: true });
  // Nobody needs anyone any more, which the heading, now focused, says.
  expect(await voiceOver.lastSpokenPhrase()).toContain(words.notStarted(1));

  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    words.notStarted(1),
  );
});
