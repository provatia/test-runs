import { expect } from "@playwright/test";
import { activated, pnpDocument } from "@provatia/kernel-testing/pnp-document";
import type { StartCode } from "@provatia/platform-client";
import { asStaff } from "@provatia/platform-testing/staff-session";

import { ENGLISH } from "../../src/locales/english.ts";
import { expectPage } from "../page.ts";
import {
  admit,
  CANDIDATE_NAME,
  enterCode,
  entryOf,
  pressStart,
  publishedExamination,
  startAttempt,
  test,
} from "./support.ts";

/**
 * platform/candidate-interface#Admitted while waiting
 * platform/candidate-interface#Details confirmed and started
 * platform/candidate-interface#Timed test
 */
test("a waiting candidate who is admitted is shown the start page, and no attempt starts until Start, which shows the first item and the test's whole 90 minutes, each file of its code asked for once", async ({
  page,
}) => {
  const asked: string[] = [];
  page.on("request", (request) => {
    const { pathname } = new URL(request.url());
    if (pathname.endsWith(".js")) {
      asked.push(pathname);
    }
  });
  const examination = await publishedExamination("nothing");
  await enterCode(page, examination.accessCode);
  await expectPage(page, ENGLISH.waiting.heading(CANDIDATE_NAME));

  await admit(examination);

  // The scenario's bound: within 2 seconds.
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    ENGLISH.start.heading(CANDIDATE_NAME),
    { timeout: 2_000 },
  );
  expect((await entryOf(examination)).attempt_count).toBe(0);
  await pressStart(page);

  await expect(page.locator("provatia-item [part=body]")).toBeVisible();
  await expect(page.locator('[part="time"]')).toHaveText(
    /^\s*1:(30:00|29:[0-5]\d)\s*$/,
  );
  expect((await entryOf(examination)).attempt_count).toBe(1);
  await page.locator('[part="next"]').click();
  await page.locator('[part="previous"]').click();
  await expect(page.getByText("1 of 4", { exact: true })).toBeVisible();
  expect(asked).toContainEqual(expect.stringMatching(/choice-interaction-/));
  expect(asked.toSorted()).toEqual([...new Set(asked)].toSorted());
});

/** player/accessibility#High-contrast theme */
test("a candidate whose record asks for high contrast reads the questions in its colours", async ({
  page,
}) => {
  const examination = await publishedExamination("nothing", {
    pnp_document: pnpDocument(activated("high-contrast")),
  });
  await startAttempt(page, examination);
  await expect(page.locator("provatia-player")).toHaveCSS(
    "color",
    "rgb(0, 0, 0)",
  );
});

/**
 * platform/candidate-interface#Code announced and typed
 * platform/candidate-interface#Code mistyped
 * platform/candidate-interface#Examination with an end
 */
test("a start code typed beside Start starts the attempt, which shows the 20 minutes the examination has left, and one refused is kept, selected, and said to be wrong or not yet released", async ({
  page,
}) => {
  const end = new Date(Date.now() + 1_200_000).toISOString();
  const examination = await publishedExamination("nothing", {
    closes_at: end,
    ends_at: end,
    start_code_minutes: 15,
  });
  await enterCode(page, examination.accessCode);
  await admit(examination);
  const field = page.getByLabel(ENGLISH.start.startCode);
  await expect(page.getByText(ENGLISH.start.announced)).toBeVisible();

  await field.fill("K7M2QX");
  await pressStart(page);
  await expect(
    page.getByText(ENGLISH.start.startCodeNotReleased),
  ).toBeVisible();
  const { code } = await asStaff<StartCode>(
    "POST",
    `/v1/examinations/${examination.id}/start-code`,
  );
  const mistyped = `${code.slice(0, 5)}${code.endsWith("0") ? "1" : "0"}`;
  await field.fill(mistyped);
  await pressStart(page);

  await expect(page.getByText(ENGLISH.start.startCodeWrong)).toBeVisible();
  await expect(field).toHaveValue(mistyped);
  await expect(field).toBeFocused();
  await expect(field).toHaveAttribute("aria-invalid", "true");
  expect(
    await field.evaluate((input: HTMLInputElement) => [
      input.selectionStart,
      input.selectionEnd,
    ]),
  ).toEqual([0, mistyped.length]);
  await expect(page.locator("provatia-item")).toHaveCount(0);
  await field.fill(code.toLowerCase());
  await field.press("Enter");
  await expect(page.locator("provatia-item [part=body]")).toBeVisible();
  await expect(page.locator('[part="time"]')).toHaveText(
    /^\s*(20:00|19:[0-5]\d)\s*$/,
  );
});
