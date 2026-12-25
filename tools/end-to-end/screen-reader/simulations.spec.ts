/**
 * What VoiceOver says of what the reference simulations add to the
 * candidate pages beyond the sample test and the examination of the
 * packages' own screen reader runs: text in Japanese with its readings and
 * in Korean, the controls of a recording, an answer made final, a question
 * that moves on when its time is up, the confirmation of a question passed
 * over, and the controls of a box that keeps its written answer in, as
 * `player/accessibility` "Keyboard and screen reader operation" requires.
 * Each test is of one behaviour, on the first reference simulation that
 * shows it.
 */
import { type VoiceOverPlaywright, voiceOverTest } from "@guidepup/playwright";
import { type Browser, expect, type Page } from "@playwright/test";
import { expectSpoken } from "@provatia/browser-testing/voice-over";
import { ENGLISH, ENGLISH_LATER } from "@provatia/player-components/locales";

import { checkAnswers } from "@provatia/player-testing/end-test";

import { enterCode } from "../steps/candidate.ts";
import { giveNeeded, type Needed } from "../steps/staff.ts";
import {
  endPart,
  publishExamination,
  through,
  TIME_ZONE,
} from "../steps/simulation.ts";

const test = voiceOverTest;

test.use({ timezoneId: TIME_ZONE });

/** The player's English words. */
const WORDS = ENGLISH.strings;

/** The presses of VoiceOver's next after which `readTo` gives up. */
const MAX_STEPS = 40;

/**
 * Has an administrator publish an examination of the reference simulation
 * of `programme`, whose test is `title`, with `settings`, to one
 * candidate, with what the test needs of them where given, and starts their
 * attempt on `page`, the window VoiceOver reads, which is brought in front.
 */
async function started(
  browser: Browser,
  page: Page,
  programme: string,
  title: string,
  settings: Partial<Parameters<typeof publishExamination>[1]> = {},
  needed?: Needed,
): Promise<void> {
  const mark = crypto.randomUUID().slice(0, 8);
  const candidate = { name: "Ani Wulandari", reference: `${mark}-1` };
  const { administrator, id, codeOf } = await publishExamination(browser, {
    programme,
    test: title,
    candidates: [candidate],
    mark,
    ...settings,
  });
  if (needed !== undefined) {
    await giveNeeded(administrator, id, candidate, needed);
  }
  await enterCode(page, codeOf(candidate));
  await page.getByRole("button", { name: "Start", exact: true }).click();
  await page.locator("provatia-item [part=body]").waitFor();
  await page.bringToFront();
}

/**
 * Moves VoiceOver on through the page, as a candidate reads it, until it
 * says a phrase that holds `text`.
 */
async function readTo(
  voiceOver: VoiceOverPlaywright,
  text: string,
): Promise<void> {
  for (let step = 0; step < MAX_STEPS; step += 1) {
    await voiceOver.next();
    if ((await voiceOver.lastSpokenPhrase()).includes(text)) {
      return;
    }
  }
  throw new Error(
    `VoiceOver said no “${text}” in ${String(MAX_STEPS)} steps: ${(
      await voiceOver.spokenPhraseLog()
    )
      .slice(-MAX_STEPS)
      .join(" | ")}`,
  );
}

/** Goes from Reading of EPS-TOPIK to Listening. */
async function toListening(page: Page): Promise<void> {
  await checkAnswers(page);
  await page
    .locator("provatia-answer-check")
    .locator('[part="end-test-part"], [part="end-test"]')
    .first()
    .click();
  await expect(page.getByText(/^Soal nomor 21:/)).toBeVisible();
}

/** Presses `key` with VoiceOver running and expects it to say `text`. */
async function pressAndHear(
  voiceOver: VoiceOverPlaywright,
  key: string,
  text: string,
): Promise<void> {
  await voiceOver.press(key, { capture: false });
  await expectSpoken(text);
}

test("VoiceOver reads a sentence of JLPT in Japanese with the reading of its kanji after it, once", async ({
  browser,
  page,
  voiceOver,
}) => {
  await started(browser, page, "jlpt", "JLPT");
  // Grammar・Reading writes its kanji with their readings.
  await endPart(page);
  await expect(page.locator("provatia-item ruby").first()).toBeVisible();
  await voiceOver.navigateToWebContent();
  // わたしは まいあさ お<ruby>茶<rt>ちゃ</rt></ruby>を ____。
  await readTo(voiceOver, "茶");
  await voiceOver.next();
  expect(await voiceOver.lastSpokenPhrase()).toContain("(ちゃ)");
  await voiceOver.next();
  expect(await voiceOver.lastSpokenPhrase()).not.toContain("ちゃ");
});

test("VoiceOver reads a sentence of EPS-TOPIK in Korean", async ({
  browser,
  page,
  voiceOver,
}) => {
  await started(browser, page, "eps-topik", "EPS-TOPIK");
  await toListening(page);
  await voiceOver.navigateToWebContent();
  await readTo(voiceOver, "이것은 제 책입니다");
});

test("VoiceOver says the Play control of a recording of JFT-Basic, that it pauses once pressed, and the volume beside it", async ({
  browser,
  page,
  voiceOver,
}) => {
  await started(browser, page, "jft-basic", "JFT-Basic");
  // The third part, Listening Comprehension, holds the recordings.
  await endPart(page);
  await endPart(page);
  const play = page.locator("provatia-media-interaction button[data-play]");
  await expect(play).toBeVisible();
  await expect(play).not.toHaveAttribute("aria-disabled", "true");
  await voiceOver.navigateToWebContent();
  await page.locator('[part="item"]').focus();
  await pressAndHear(voiceOver, "Tab", `${WORDS.media.play} button`);
  await pressAndHear(voiceOver, "Space", WORDS.media.pause);
  await pressAndHear(voiceOver, "Tab", WORDS.media.volume);
  await pressAndHear(voiceOver, "Down", "90%");
});

test("VoiceOver says of a question of EPS-TOPIK that the first answer confirmed is final, the control that confirms the option chosen, and that the answer is final", async ({
  browser,
  page,
  voiceOver,
}) => {
  await started(browser, page, "eps-topik", "EPS-TOPIK", {
    finalWhenChosen: true,
  });
  await voiceOver.navigateToWebContent();
  await readTo(
    voiceOver,
    "The first answer you confirm is final: choose an option, then confirm it.",
  );
  // VoiceOver's cursor gave the focus to each option it passed, and the
  // browser takes Tab into a group with none checked to the option
  // focused last.
  await page.locator('[part="item"]').focus();
  await pressAndHear(voiceOver, "Tab", "Jawaban D radio button");
  await voiceOver.press("Space", { capture: false });
  await expect(
    page.getByRole("button", { name: /as your final answer$/ }),
  ).toBeVisible();
  // The control below the options.
  await voiceOver.press("Tab", { capture: false });
  await expectSpoken("as your final answer");
  await voiceOver.press("Space", { capture: false });
  await expectSpoken("Your answer is final.");
  await expect(page.getByRole("radio", { name: "Jawaban D" })).toBeChecked();
});

test("VoiceOver says that the time of a question of EPS-TOPIK Listening is up as the next opens by itself", async ({
  browser,
  page,
  voiceOver,
}) => {
  await started(browser, page, "eps-topik", "EPS-TOPIK");
  // VoiceOver is brought to the page before the 27 seconds of the first
  // question of Listening start, which it took longer than on a loaded
  // machine.
  await voiceOver.navigateToWebContent();
  await toListening(page);
  await page.locator('[part="item"]').focus();
  await expect(page.getByText(/^Soal nomor 22:/)).toBeVisible({
    timeout: 40_000,
  });
  await expectSpoken(WORDS.notices.ended("Soal nomor 21"));
});

test("VoiceOver says that a question of EPS-TOPIK Listening left without an answer does not open again, and the control that goes on", async ({
  browser,
  page,
  voiceOver,
}) => {
  await started(browser, page, "eps-topik", "EPS-TOPIK");
  await toListening(page);
  // The question is held while its recording plays twice.
  await expect(
    page.locator("provatia-media-interaction button[data-play]"),
  ).toHaveAttribute("aria-disabled", "true", { timeout: 40_000 });
  await voiceOver.navigateToWebContent();
  const next = page.locator('provatia-navigation [part="next"]');
  await next.focus();
  await pressAndHear(voiceOver, "Space", ENGLISH_LATER.check.lastUnanswered);
  await readTo(voiceOver, WORDS.notices.noReturn);
  await pressAndHear(voiceOver, "Tab", `${ENGLISH_LATER.check.goOn} button`);
});

test("VoiceOver says the controls of TOEIC Writing that keep the answer in its box, and the text they bring back", async ({
  browser,
  page,
  voiceOver,
}) => {
  await started(
    browser,
    page,
    "toeic",
    "TOEIC",
    {},
    {
      parts: ["Writing, questions 1 to 5"],
    },
  );
  const box = page.getByRole("textbox").first();
  await through(page, box);
  await voiceOver.navigateToWebContent();
  await box.focus();
  await voiceOver.type("Mars has two moons", { capture: false });
  await expect(box).toHaveValue("Mars has two moons");
  // The controls stand above the box, each dimmed while it has nothing to
  // do; a run of typing ends after a pause of a second, which Undo then
  // takes back.
  for (const name of ["Redo dimmed", "Undo"]) {
    await pressAndHear(voiceOver, "Shift+Tab", `${name} button`);
  }
  await voiceOver.press("Space", { capture: false });
  await expect(box).toHaveValue("");
  for (const name of ["Paste", "Copy", "Cut"]) {
    await pressAndHear(voiceOver, "Shift+Tab", `${name} dimmed button`);
  }
  for (let step = 0; step < 4; step += 1) {
    await voiceOver.press("Tab", { capture: false });
  }
  await expectSpoken("Redo button");
  await voiceOver.press("Space", { capture: false });
  await expect(box).toHaveValue("Mars has two moons");
});
