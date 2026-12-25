import { expect, type Locator } from "@playwright/test";
import { checkScreen, reach } from "@provatia/platform-testing/screen-check";
import {
  ENGLISH as PLAYER_ENGLISH,
  ENGLISH_LATER as PLAYER_ENGLISH_LATER,
  INDONESIAN as PLAYER_INDONESIAN,
  INDONESIAN_LATER as PLAYER_INDONESIAN_LATER,
} from "@provatia/player-components/locales";

import { ENGLISH } from "../../src/locales/english.ts";
import { INDONESIAN } from "../../src/locales/indonesian.ts";
import {
  admitEvery,
  CANDIDATE_NAME,
  closeAndRelease,
  ORGANIZATION,
  PAGES,
  publishedExamination,
  test,
} from "./support.ts";

/** Each language of the pages, with a browser that prefers it. */
const LANGUAGES = [
  {
    browserLocale: "en-US",
    strings: ENGLISH.strings,
    player: { ...PLAYER_ENGLISH.strings, later: PLAYER_ENGLISH_LATER },
  },
  {
    browserLocale: "id-ID",
    strings: INDONESIAN.strings,
    player: { ...PLAYER_INDONESIAN.strings, later: PLAYER_INDONESIAN_LATER },
  },
] as const;

/** What the first item of the examination package shows in a review. */
const CONTENT = [
  "Mars examination",
  "Moons of Mars",
  "How many moons does Mars have?",
  "One",
  "Two",
  "Three",
];

/** A time as the pages show it, in either language. */
const TIME =
  /^(\w+ \d{1,2}, 2\d{3}, \d{2}:\d{2}|\d{1,2} \w+ 2\d{3}, \d{2}\.\d{2})$/;

for (const { browserLocale, strings, player } of LANGUAGES) {
  test.describe(`with a browser that prefers ${browserLocale}`, () => {
    test.use({ locale: browserLocale });

    test("a candidate enters, waits, starts and takes the examination, and reviews the released result with the keyboard alone, each page passing the screen check", async ({
      page,
    }) => {
      const examination = await publishedExamination("score_and_responses");
      const heading = page.getByRole("heading", { level: 1 });
      const data = [
        // The score of the result.
        "1",
        CANDIDATE_NAME,
        examination.reference,
        examination.title,
        ORGANIZATION,
        TIME,
      ];
      const check = (more: readonly string[] = []) =>
        checkScreen(page, { pages: strings, player }, [...data, ...more]);
      /** Reaches `control` and presses `key` on it. */
      const press = async (control: Locator, key = "Enter") => {
        await reach(page, control);
        await page.keyboard.press(key);
      };
      const field = page.getByLabel(strings.entry.accessCode);
      const button = (name: string) => page.getByRole("button", { name });

      await page.goto(PAGES);
      await expect(heading).toHaveText(strings.entry.title);
      await check();
      await press(button(strings.entry.enter));
      await expect(page.getByText(strings.entry.incomplete(12))).toBeVisible();
      await check();
      await reach(page, field);
      await page.keyboard.type("0000AAAA0000");
      await expect(page.getByText(strings.entry.unknownCode)).toBeVisible();
      await check();

      // The code that was not taken is selected, so that the next replaces it.
      await page.keyboard.type(examination.accessCode);
      await expect(heading).toHaveText(strings.waiting.heading(CANDIDATE_NAME));
      await expect(heading).toBeFocused();
      await check();

      await admitEvery(examination);
      await expect(heading).toHaveText(strings.start.heading(CANDIDATE_NAME));
      await expect(heading).toBeFocused();
      await check();
      await press(button(strings.start.start));
      await expect(heading).toHaveText(strings.attempt.title);
      await expect(heading).toBeFocused();
      const choice = page.getByRole("radio", { name: "Two" });
      // The Tab key reaches the group, and the arrow keys choose in it.
      await press(page.getByRole("radio", { name: "One" }), "ArrowDown");
      await expect(choice).toBeChecked();
      await expect(
        page.getByText(player.save.saved, { exact: true }),
      ).toBeVisible();
      await press(page.locator('[part="place"]'));
      await press(page.locator('provatia-progress [part="check"]'));
      await expect(page.locator("provatia-answer-check h2")).toBeFocused();
      await press(button(strings.attempt.end));
      await expect(heading).toHaveText(strings.end.allSaved(strings.end.ended));
      await expect(heading).toBeFocused();
      await check();

      await closeAndRelease(examination);
      await page.goto(PAGES);
      await reach(page, field);
      await page.keyboard.type(examination.accessCode);
      await expect(heading).toHaveText(examination.title);
      await expect(heading).toBeFocused();
      await check();
      await press(button(strings.result.review));
      await expect(heading).toHaveText(strings.review.title);
      await expect(page.locator("provatia-review")).toBeVisible();
      await expect(choice).toBeChecked();
      await check(CONTENT);
      await press(button(strings.review.toResult));
      await expect(heading).toHaveText(examination.title);
    });

    /**
     * platform/candidate-interface#Result cancelled by keyboard
     * platform/candidate-interface#Result cancelled
     * platform/candidate-interface#Cancel not confirmed
     * platform/candidate-interface#Result at the end
     */
    test("a candidate reads the result at the end, goes back from a cancel, and cancels it with the keyboard alone, each step passing the screen check", async ({
      page,
    }) => {
      const examination = await publishedExamination("score", {
        resultsReleased: "at_completion",
        candidatesMayCancel: true,
      });
      const heading = page.getByRole("heading", { level: 1 });
      const words = strings.choice;
      const check = () =>
        checkScreen(page, { pages: strings, player }, [
          // The score of the result, of no answer.
          "0",
          CANDIDATE_NAME,
          examination.reference,
          examination.title,
          ORGANIZATION,
        ]);
      const press = async (control: Locator) => {
        await reach(page, control);
        await page.keyboard.press("Enter");
      };
      const button = (name: string) =>
        page.getByRole("button", { name, exact: true });

      await page.goto(PAGES);
      await reach(page, page.getByLabel(strings.entry.accessCode));
      await page.keyboard.type(examination.accessCode);
      await expect(heading).toHaveText(strings.waiting.heading(CANDIDATE_NAME));
      await admitEvery(examination);
      await press(button(strings.start.start));
      await expect(heading).toHaveText(strings.attempt.title);
      await press(page.locator('[part="place"]'));
      await press(page.locator('provatia-progress [part="check"]'));
      await press(button(strings.attempt.end));
      await expect(heading).toHaveText(strings.end.allSaved(strings.end.ended));
      await expect(page.locator(".score")).toBeVisible({ timeout: 10_000 });
      await expect(page.getByText(words.consequence).first()).toBeVisible();
      await expect(button(words.keep)).toBeVisible();
      await check();

      await press(button(words.cancel));
      const confirmation = page.getByRole("alertdialog", {
        name: words.confirmation,
      });
      await expect(confirmation).toHaveAccessibleDescription(words.consequence);
      await expect(button(words.back)).toBeFocused();
      await check();
      await press(button(words.back));
      await expect(confirmation).toBeHidden();
      await expect(button(words.cancel)).toBeFocused();
      await expect(button(words.keep)).toBeVisible();

      await press(button(words.cancel));
      await page.keyboard.press("Shift+Tab");
      await expect(button(words.confirm)).toBeFocused();
      await page.keyboard.press("Enter");
      await expect(page.getByText(words.cancelled)).toBeVisible();
      await expect(heading).toBeFocused();
      await expect(page.locator(".score")).toHaveCount(0);
      await expect(button(words.keep)).toHaveCount(0);
      await check();
    });
  });
}
