import { expect, test } from "@playwright/test";
import { CandidateClient } from "@provatia/kernel-client";
import { kernelUrl } from "@provatia/kernel-testing/environment";
import { startAttemptOf } from "@provatia/kernel-testing/management";
import { PLANETS } from "@provatia/kernel-testing/test-packages";
import { checkAnswers } from "@provatia/player-testing/end-test";
import { openHostPage } from "@provatia/player-testing/host-page";
import { storedSaves } from "@provatia/player-testing/indexed-db";

import { startEssay } from "../essay.ts";

const CHOICE_B = { RESPONSE: { base: { identifier: "ChoiceB" } } };

/** The responses the kernel recorded for the item the candidate is at. */
async function recordedResponses(candidateSessionToken: string) {
  const client = await CandidateClient.connect({
    baseUrl: kernelUrl(),
    candidateSessionToken,
  });
  return (await client.item()).responses;
}

/** player/attempt-controller#Page reload */
test("after a reload the player shows the same item with the saved response", async ({
  page,
}) => {
  const { candidateSessionToken } = await startAttemptOf(PLANETS);
  await openHostPage(page, candidateSessionToken);
  await page.locator('[data-choice-identifier="ChoiceB"]').check();
  await expect(
    page.locator('provatia-save-indicator [part="status"]'),
  ).toHaveText("Saved");
  await page.reload();
  await expect(
    page.getByText("Which planet is known as the red planet?"),
  ).toBeVisible();
  await expect(
    page.locator('[data-choice-identifier="ChoiceB"]'),
  ).toBeChecked();
});

/** player/attempt-controller#Browser closed while offline */
test("a response held when the page was closed offline is sent when it is opened again", async ({
  browser,
  context,
}) => {
  const { candidateSessionToken } = await startAttemptOf(PLANETS);
  const first = await context.newPage();
  await openHostPage(first, candidateSessionToken);
  await expect(
    first.locator('[data-choice-identifier="ChoiceB"]'),
  ).toBeVisible();
  await context.setOffline(true);
  await first.locator('[data-choice-identifier="ChoiceB"]').check();
  // The response is held once it is written to the device's IndexedDB.
  await expect.poll(() => first.evaluate(storedSaves, {})).toHaveLength(1);
  // The device is opened again from what it stores, and the first page stays
  // offline: Chromium connects a page again while it closes, which then sends.
  const device = await browser.newContext({
    storageState: await context.storageState({ indexedDB: true }),
  });
  expect(await recordedResponses(candidateSessionToken)).toEqual({
    RESPONSE: { base: null },
  });

  const second = await device.newPage();
  await openHostPage(second, candidateSessionToken);
  await expect(
    second.locator('provatia-save-indicator [part="status"]'),
  ).toHaveText("Saved");
  await expect(
    second.locator('[data-choice-identifier="ChoiceB"]'),
  ).toBeChecked();
  expect(await recordedResponses(candidateSessionToken)).toEqual(CHOICE_B);
  await device.close();
});

/** player/shell#Leaving with unsaved responses */
test("leaving the page while a response is held and not saved asks the browser to confirm", async ({
  context,
}) => {
  const { candidateSessionToken } = await startAttemptOf(PLANETS);
  const page = await context.newPage();
  await openHostPage(page, candidateSessionToken);
  await expect(
    page.locator('[data-choice-identifier="ChoiceB"]'),
  ).toBeVisible();
  await context.setOffline(true);
  await page.locator('[data-choice-identifier="ChoiceB"]').check();
  await expect(
    page.locator('provatia-save-indicator [part="status"]'),
  ).toHaveText("On this device");
  const dialog = page.waitForEvent("dialog");
  await page.close({ runBeforeUnload: true });
  const asked = await dialog;
  expect(asked.type()).toBe("beforeunload");
  await asked.accept();
});

/** player/shell#Leaving with unsaved responses */
test("leaving the page once every response is saved asks nothing", async ({
  context,
}) => {
  const { candidateSessionToken } = await startAttemptOf(PLANETS);
  const page = await context.newPage();
  await openHostPage(page, candidateSessionToken);
  await page.locator('[data-choice-identifier="ChoiceB"]').check();
  await expect(
    page.locator('provatia-save-indicator [part="status"]'),
  ).toHaveText("Saved");
  let isAsked = false;
  page.on("dialog", () => {
    isAsked = true;
  });
  const closed = page.waitForEvent("close");
  await page.close({ runBeforeUnload: true });
  await closed;
  expect(isAsked).toBe(false);
});

/** player/rendering#Page reloaded while typing */
test("text typed just before the page is reloaded is shown again", async ({
  page,
}) => {
  page.on("dialog", (dialog) => void dialog.accept());
  await openHostPage(page, (await startEssay()).candidateSessionToken);
  const field = page.locator("provatia-extended-text-interaction textarea");
  await field.pressSequentially("Its dust holds iron.");
  await page.reload();
  await expect(field).toHaveValue("Its dust holds iron.");
});

/** player/rendering#Page left by Back while typing */
test("text typed just before the page is left by Back is shown once it is opened again", async ({
  page,
}) => {
  page.on("dialog", (dialog) => void dialog.accept());
  const { candidateSessionToken } = await startEssay();
  await openHostPage(page, candidateSessionToken);
  const field = page.locator("provatia-extended-text-interaction textarea");
  await field.pressSequentially("Its dust holds iron.");
  await page.goBack();
  await openHostPage(page, candidateSessionToken);
  await expect(field).toHaveValue("Its dust holds iron.");
});

/** player/shell#Leaving while typing */
test("leaving the page while the candidate types asks the browser to confirm", async ({
  context,
}) => {
  const page = await context.newPage();
  await openHostPage(page, (await startEssay()).candidateSessionToken);
  await page
    .locator("provatia-extended-text-interaction textarea")
    .pressSequentially("Iron");
  await context.setOffline(true);
  const dialog = page.waitForEvent("dialog");
  await page.close({ runBeforeUnload: true });
  const asked = await dialog;
  expect(asked.type()).toBe("beforeunload");
  await asked.accept();
});

/** player/shell#End while offline */
test("a candidate whose connection drops after the first question still reads the page before the end, and ends the attempt from it", async ({
  context,
  page,
}) => {
  const { candidateSessionToken } = await startAttemptOf(PLANETS);
  const words = page.waitForResponse(/\/later-english-[^/]*\.js$/);
  await openHostPage(page, candidateSessionToken);
  await (await words).finished();
  await context.setOffline(true);
  await checkAnswers(page);
  const heading = page.locator("provatia-answer-check h2");
  await expect(heading).toContainText("not answered");
  await expect(heading).toBeFocused();
  await page.locator('provatia-answer-check [part="end-test"]').click();
  await expect(page.locator("provatia-notices")).toContainText("offline");
  await context.setOffline(false);
  await expect(page.locator("provatia-player .over h2")).toBeFocused();
});
