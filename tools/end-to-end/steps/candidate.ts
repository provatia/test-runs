/**
 * The part of a candidate in an examination, done on the candidate pages
 * and in the player they show, in English.
 */
import { expect, type Locator, type Page } from "@playwright/test";
import { endTest } from "@provatia/player-testing/end-test";
import { DOUBLE_CLICK_MILLISECONDS } from "@provatia/tokens/presses";

/** Enters `accessCode` on the entry page. */
export async function enterCode(page: Page, accessCode: string): Promise<void> {
  await page.goto("/candidate/");
  // The page enters by itself once the code is whole.
  await page.getByLabel("Code on your slip").fill(accessCode);
}

/** Expects `page` to be the one titled `title`. */
export async function expectPage(page: Page, title: string): Promise<void> {
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(title);
}

/**
 * Checks the sound and the microphone on the start page, each of whose
 * controls `press` presses, and which shows Start once both are heard.
 */
export async function checkDevice(
  page: Page,
  press = (control: Locator) => control.click(),
): Promise<void> {
  const button = (name: string) =>
    page.getByRole("button", { name, exact: true });
  await press(button("Play the sound"));
  await expect(page.getByText("The sound has ended.")).toBeVisible();
  await press(button("Yes, I heard it"));
  await press(button("Record"));
  // The 5 seconds recorded are played back.
  await expect(page.getByText("Your recording has ended.")).toBeVisible();
  await press(button("Yes, I heard it"));
  await expect(button("Start")).toBeVisible();
}

/**
 * Presses Start on the start page of `name`, who is admitted, and expects
 * the first item.
 */
export async function startAttempt(page: Page, name: string): Promise<void> {
  await expectPage(page, `You may start, ${name}.`);
  await page.getByRole("button", { name: "Start" }).click();
  await expect(page.locator("provatia-item [part=body]")).toBeVisible();
}

/** Answers the first item, on the moons of Mars, rightly. */
export async function answerMoons(page: Page): Promise<void> {
  await page.getByRole("radio", { name: "Two" }).click();
  await expect(page.getByText("Saved", { exact: true })).toBeVisible();
}

/**
 * Takes a break from the question screen, and returns to the same question
 * once `during` is done.
 */
export async function takeBreak(
  page: Page,
  during: () => Promise<void>,
): Promise<void> {
  await page.getByRole("button", { name: "Take a break" }).click();
  await expect(
    page.getByText("You are on a break. Your time stands still."),
  ).toBeVisible();
  await expect(page.locator("provatia-item [part=body]")).toBeHidden();
  await during();
  await page.getByRole("button", { name: "Go on with the test" }).click();
  await expect(page.getByRole("radio", { name: "Two" })).toBeChecked();
}

/** Goes from the first item to the essay, writes `essay`, and ends. */
export async function writeEssayAndEnd(
  page: Page,
  essay: string,
): Promise<void> {
  await page.locator('[part="next"]').click();
  await page.getByRole("textbox", { name: "Why is Mars red?" }).fill(essay);
  await expect(page.getByText("Saved", { exact: true })).toBeVisible();
  await endTest(page);
  await expectPage(page, "Done. All your answers are saved.");
}

/** Enters `accessCode` again, and expects the result to read `score`. */
export async function expectResult(
  page: Page,
  accessCode: string,
  score: string,
): Promise<void> {
  await enterCode(page, accessCode);
  await expect(page.locator(".score")).toHaveText(score);
}

/**
 * Expects the result shown to say that the candidate passed, or that they did
 * not, and that every point is of the topic of the questions that have none.
 */
export async function expectPassed(
  page: Page,
  passed: "Yes" | "No",
  score: string,
): Promise<void> {
  const values = page.locator(".values");
  await expect(values).toHaveText(new RegExp(`Passed\\s*${passed}`));
  await expect(values).toHaveText(new RegExp(`Other\\s*${score}\\b`));
}

/**
 * Waits until the player takes a press on the question that `page` has just
 * come to, by a press made by `pressedAt`: for a while it takes none on one
 * that comes later than a double click, or by itself (`docs/player.md`).
 */
export async function untilPressesCount(
  page: Page,
  pressedAt: number,
): Promise<void> {
  if (Date.now() - pressedAt > DOUBLE_CLICK_MILLISECONDS / 2) {
    await page.waitForTimeout(DOUBLE_CLICK_MILLISECONDS);
  }
}
