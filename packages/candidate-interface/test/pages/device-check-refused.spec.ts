/**
 * The device check of the start page, in Chromium with its fake
 * microphone, which the browser refuses the page as a candidate who does
 * not allow it.
 */
import { expect } from "@playwright/test";
import { checkScreen } from "@provatia/platform-testing/screen-check";

import { ENGLISH } from "../../src/locales/english.ts";
import {
  CANDIDATE_NAME,
  deviceCheckOf,
  expectPage,
  fakeMicrophone,
  ORGANIZATION,
  publishedExamination,
  startPage,
  test,
} from "./support.ts";

/** The English strings of the pages. */
const STRINGS = ENGLISH.strings;

test.use(fakeMicrophone(false));

/** platform/candidate-interface#Microphone refused by the browser */
test("a candidate whose browser refuses the microphone is told how to allow it and to tell the invigilator, may check again, and is shown Start once they go on without the check", async ({
  page,
}) => {
  const words = STRINGS.deviceCheck;
  const examination = await publishedExamination("nothing", {
    deviceCheck: "sound_and_microphone",
  });
  const { step, status, button, start } = deviceCheckOf(page);
  const recordRefused = async () => {
    await button(words.play).click();
    await expect(status).toHaveText(words.soundEnded);
    await button(words.heard).click();
    await button(words.record).click();
    await expect(step).toHaveText(`${words.refused} ${words.tell}`);
    await expect(step).toBeFocused();
    await expect(start).toHaveCount(0);
  };
  await startPage(page, examination);

  await recordRefused();
  await checkScreen(page, STRINGS, [
    CANDIDATE_NAME,
    examination.reference,
    examination.title,
    ORGANIZATION,
  ]);
  await button(words.again).click();
  await expect(step).toHaveText(words.listen);
  await recordRefused();
  await button(words.goOn).click();

  await expect(step).toHaveText(words.skipped);
  await start.click();
  await expectPage(page, STRINGS.attempt.title);
});
