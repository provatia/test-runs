import { expect } from "@playwright/test";
import { editedPackage } from "@provatia/platform-testing/packages";
import { ENGLISH as PLAYER_ENGLISH } from "@provatia/player-components/locales";

import { ENGLISH } from "../../src/locales/english.ts";
import {
  enterCode,
  pressStart,
  publishedExamination,
  test,
} from "./support.ts";

/** platform/candidate-interface#Volume set in the check */
test("a candidate who sets the volume to 50% in the check hears the first recording of the test at 50%", async ({
  page,
}) => {
  const { media } = PLAYER_ENGLISH.strings;
  const words = ENGLISH.deviceCheck;
  const examination = await publishedExamination("nothing", {
    archive: editedPackage("operations", [
      // The first item, instead of a report to write.
      { path: "test.xml", from: "items/report.xml", to: "items/tone.xml" },
    ]),
    qti_identifier: "operations-mars",
    admitted_by: "automatic",
    device_check: "sound",
  });
  const button = (name: string) =>
    page.getByRole("button", { name, exact: true });
  const range = page.getByRole("slider", { name: media.volume });
  await enterCode(page, examination.accessCode);
  await range.focus();
  await page.keyboard.press("End");
  for (let presses = 0; presses < 5; presses += 1) {
    await page.keyboard.press("ArrowDown");
  }
  await expect(range).toHaveAttribute("aria-valuetext", "50%");
  await button(words.play).click();
  await button(words.heard).click();
  await pressStart(page);

  await button(media.play).click();
  const recording = page.locator("provatia-media-interaction audio");
  await expect(recording).toHaveJSProperty("ended", true);
  await expect(recording).toHaveJSProperty("volume", 0.5);
  await expect(range).toHaveAttribute("aria-valuetext", "50%");
});
