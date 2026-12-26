import { expect } from "@playwright/test";
import type { StartCode } from "@provatia/platform-client";
import { asStaff } from "@provatia/platform-testing/staff-session";

import { ENGLISH as EXAMINATIONS } from "../../src/locales/examinations/english.ts";
import {
  enrolledMember,
  importMarkedPackage,
  publishedExamination,
  signInAs,
  administratorTest as test,
} from "./support.ts";

/** The words of the start code on the invigilation screen. */
const WORDS = EXAMINATIONS.invigilation.startCode;

/** A published examination whose start code changes every 15 minutes. */
async function withStartCode(): Promise<string> {
  const { id } = await publishedExamination(await importMarkedPackage(), 1, {
    start_code_minutes: 15,
  });
  return id;
}

/** platform/staff-interface/invigilation#Invigilator without the release */
test("an invigilator sees that the coordinator releases the start code, and no control that releases it", async ({
  page,
  baseURL,
}) => {
  const id = await withStartCode();
  await signInAs(page, baseURL ?? "", await enrolledMember("invigilator"));

  await page.goto(`/examinations/${id}/invigilation`);

  await expect(page.getByText(WORDS.byCoordinator)).toBeVisible();
  await expect(page.getByRole("button", { name: WORDS.release })).toHaveCount(
    0,
  );
  const { code } = await asStaff<StartCode>(
    "POST",
    `/v1/examinations/${id}/start-code`,
  );
  // "Invigilation follows the examination": within 5 seconds.
  await expect(page.getByText(code, { exact: true })).toBeVisible({
    timeout: 5_000,
  });
});

/**
 * platform/staff-interface/invigilation#Code changed while shown
 * platform/staff-interface/invigilation#Start code on the invigilation screen
 */
test("a coordinator releases the start code, shown in large text on a phone, which the screen replaces as it changes", async ({
  page,
}) => {
  const id = await withStartCode();
  await page.setViewportSize({ width: 320, height: 640 });
  await page.clock.install();
  await page.goto(`/examinations/${id}/invigilation`);

  await page.getByRole("button", { name: WORDS.release }).click();
  const shown = page.locator(".staff-start-code");
  await expect(shown).toBeVisible();
  const { code, changes_at: changesAt } = await asStaff<StartCode>(
    "GET",
    `/v1/examinations/${id}/start-code`,
  );
  await expect(shown).toHaveText(code);
  const height = await shown.evaluate((element) =>
    Number.parseFloat(getComputedStyle(element).fontSize),
  );
  expect(height).toBeGreaterThanOrEqual(48);
  const box = await shown.boundingBox();
  expect((box?.x ?? 320) + (box?.width ?? 320)).toBeLessThanOrEqual(320);
  // The assessment platform changes the code by its own clock, which no
  // test may wait for: the code of the next period is answered in its place.
  const next = "K7M2QX";
  const nextChange = new Date(Date.parse(changesAt) + 900_000).toISOString();
  await page.route(`**/v1/examinations/${id}/start-code`, (route) =>
    route.request().method() === "GET"
      ? route.fulfill({
          json: { code: next, changes_at: nextChange },
        })
      : route.fallback(),
  );
  await page.clock.fastForward(Date.parse(changesAt) - Date.now() + 5_000);

  await expect(shown).toHaveText(next);
  const changes = await page.evaluate(
    (instant) =>
      new Date(instant).toLocaleTimeString("en-GB", {
        hour: "2-digit",
        minute: "2-digit",
      }),
    nextChange,
  );
  await expect(page.getByText(WORDS.changesAt(changes))).toBeVisible();
});
