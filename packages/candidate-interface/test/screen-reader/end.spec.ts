import { voiceOverTest as test } from "@guidepup/playwright";
import { expect } from "@playwright/test";
import { expectSpoken } from "@provatia/browser-testing/voice-over";

import { ENGLISH } from "../../src/locales/english.ts";
import { expectPage, PAGES } from "../page.ts";
import {
  admit,
  CANDIDATE_NAME,
  close,
  enterCode,
  pressStart,
  publishedExamination,
} from "../pages/support.ts";

/** platform/candidate-interface#End heard by a screen reader */
test("VoiceOver says that the examination is over and every answer saved when an invigilator closes it, the candidate doing nothing", async ({
  page,
  voiceOver,
}) => {
  const { end, waiting } = ENGLISH;
  const examination = await publishedExamination("nothing");
  await page.goto(PAGES);
  await enterCode(page, examination.accessCode);
  await expectPage(page, waiting.heading(CANDIDATE_NAME));
  await admit(examination);
  await pressStart(page);
  await expect(page.locator("provatia-item [part=body]")).toBeVisible();
  await voiceOver.navigateToWebContent();

  await close(examination);

  await expectSpoken(end.allSaved(end.over));
});
