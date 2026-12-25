import { voiceOverTest as test } from "@guidepup/playwright";
import { expectSpoken } from "@provatia/browser-testing/voice-over";
import { reach } from "@provatia/platform-testing/screen-check";
import { answerWith } from "@provatia/platform-testing/stand-in";

import { ENGLISH } from "../../src/locales/text-editor/english.ts";

/** The gallery `pnpm build-gallery` writes, which shows the editor alone. */
const GALLERY = new URL("../../storybook-static/", import.meta.url);

test("VoiceOver says the name of a text and of each button for its markup", async ({
  page,
  voiceOver,
}) => {
  await answerWith(page, (path) => new URL(`.${path}`, GALLERY), {});
  await page.goto(
    "https://gallery.example/iframe.html?id=controls-text-editor--default&viewMode=story",
  );
  const bold = page.getByRole("button", { name: ENGLISH.styles.strong });
  await bold.waitFor();
  await voiceOver.navigateToWebContent();

  await reach(page, bold);
  await expectSpoken(ENGLISH.styles.strong);
  await voiceOver.press("Right", { capture: false });
  await expectSpoken(ENGLISH.styles.em);
  await voiceOver.press("Tab", { capture: false });
  await expectSpoken("Question");
});
