import { expect, type Locator } from "@playwright/test";
import { reach } from "@provatia/platform-testing/screen-check";

import { ENGLISH } from "../../src/locales/english.ts";
import { PAGES } from "../page.ts";
import {
  admit,
  CANDIDATE_NAME,
  closeAndRelease,
  publishedExamination,
  test,
} from "./support.ts";

/**
 * platform/candidate-interface#Result with a review of responses
 * platform/candidate-interface#First question heard
 */
test("a candidate enters, waits, starts and takes the examination, and reads the released result and its review with the keyboard alone, each page taking the focus to its heading, and the first question from there", async ({
  page,
}) => {
  const examination = await publishedExamination("score_and_responses");
  const heading = page.getByRole("heading", { level: 1 });
  const expectHeading = async (title: string) => {
    await expect(heading).toHaveText(title);
    await expect(heading).toBeFocused();
  };
  /** Reaches `control` and presses `key` on it. */
  const press = async (control: Locator, key = "Enter") => {
    await reach(page, control);
    await page.keyboard.press(key);
  };
  const button = (name: string) => page.getByRole("button", { name });
  const field = page.getByLabel(ENGLISH.entry.accessCode);

  await page.goto(PAGES);
  await press(button(ENGLISH.entry.enter));
  await expect(page.getByText(ENGLISH.entry.incomplete(12))).toBeVisible();
  await reach(page, field);
  await page.keyboard.type("0000AAAA0000");
  await expect(page.getByText(ENGLISH.entry.unknownCode)).toBeVisible();
  // The code that was not taken is selected, so that the next replaces it.
  await page.keyboard.type(examination.accessCode);
  await expectHeading(ENGLISH.waiting.heading(CANDIDATE_NAME));

  await admit(examination);
  await expectHeading(ENGLISH.start.heading(CANDIDATE_NAME));
  await press(button(ENGLISH.start.start));
  await expect(heading).toHaveText(ENGLISH.attempt.title);
  // From the heading, which had the focus while the attempt opened.
  await expect(page.locator('provatia-player [part="item"]')).toBeFocused();
  const choice = page.getByRole("radio", { name: "Two" });
  // The Tab key reaches the group, and the arrow keys choose in it.
  await press(page.getByRole("radio", { name: "One" }), "ArrowDown");
  await expect(choice).toBeChecked();
  await expect(page.getByText("Saved", { exact: true })).toBeVisible();
  await press(page.locator('[part="place"]'));
  await press(page.locator('provatia-progress [part="check"]'));
  await expect(page.locator("provatia-answer-check h2")).toBeFocused();
  await press(button(ENGLISH.attempt.end));
  await expectHeading(ENGLISH.end.allSaved(ENGLISH.end.ended));

  await closeAndRelease(examination);
  await page.goto(PAGES);
  await reach(page, field);
  await page.keyboard.type(examination.accessCode);
  await expectHeading(examination.title);
  await expect(page.locator(".score")).toHaveText(/^\s*1\s+of 12\s*$/);
  // The review opens as often as the candidate asks.
  for (let opened = 0; opened < 2; opened += 1) {
    await press(button(ENGLISH.result.review));
    await expectHeading(ENGLISH.review.title);
    await expect(choice).toBeChecked();
    await press(button(ENGLISH.review.toResult));
    await expectHeading(examination.title);
  }
  // The next person at the computer is asked for an access code.
  await page.reload();
  await expect(heading).toHaveText(ENGLISH.entry.title);
});
