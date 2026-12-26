import { voiceOverTest as test } from "@guidepup/playwright";
import { expectSpoken } from "@provatia/browser-testing/voice-over";

import { ENGLISH } from "../../src/locales/english.ts";
import { CHOICE_LABELS } from "../../src/locales/languages.ts";
import { expectPage, PAGES } from "../page.ts";
import {
  admit,
  CANDIDATE_NAME,
  publishedExamination,
} from "../pages/support.ts";

/** platform/candidate-interface#Entry by keyboard and screen reader */
test("VoiceOver says the name of a candidate who enters their access code with the keyboard, that they are waiting, that they may start once admitted, and that their examination starts at Start", async ({
  page,
  voiceOver,
}) => {
  const { attempt, entry, start, waiting } = ENGLISH;
  const examination = await publishedExamination("nothing");
  await page.goto(PAGES);
  await expectPage(page, entry.title);
  await voiceOver.navigateToWebContent();

  await voiceOver.press("Tab", { capture: false });
  await expectSpoken(CHOICE_LABELS.en);
  await voiceOver.press("Tab", { capture: false });
  await expectSpoken(entry.accessCode);
  // The last symbol enters, which the field's description has said.
  await voiceOver.type(examination.accessCode, { capture: false });
  await expectSpoken(waiting.heading(CANDIDATE_NAME));

  await admit(examination);
  await expectSpoken(start.heading(CANDIDATE_NAME));
  await voiceOver.press("Tab", { capture: false });
  await expectSpoken(start.start);
  await voiceOver.press("Space", { capture: false });
  await expectSpoken(attempt.title);
});
