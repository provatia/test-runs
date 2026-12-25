import { expect, type Page } from "@playwright/test";
import type { StartCode } from "@provatia/platform-client";
import { asStaff } from "@provatia/platform-testing/staff-session";

import { ATTEMPT_STRINGS } from "../../src/locales/attempt.ts";
import { ENGLISH } from "../../src/locales/english.ts";
import {
  admitEvery,
  CANDIDATE_NAME,
  enterCode,
  entryOf,
  expectPage,
  ORGANIZATION,
  PAGES,
  pressStart,
  publishedExamination,
  type PublishedExamination,
  test,
} from "./support.ts";

/** The waiting page of `examination`, once the candidate entered its code. */
async function waiting(
  page: Page,
  examination: PublishedExamination,
): Promise<void> {
  await page.goto(PAGES);
  await expectPage(page, ENGLISH.entry.title);
  await expect(page.getByText(ORGANIZATION)).toHaveCount(0);
  await expect(page).not.toHaveTitle(new RegExp(ORGANIZATION));
  await enterCode(page, examination.accessCode);
  await expectPage(page, ENGLISH.waiting.heading(CANDIDATE_NAME));
  await expect(page.getByText(ORGANIZATION)).toBeVisible();
  await expect(page).toHaveTitle(new RegExp(` – ${ORGANIZATION}$`));
  await expect(page.getByText(ENGLISH.waiting.explanation)).toBeVisible();
  await expect(page.getByText(examination.reference)).toBeVisible();
  await expect(page.getByText(examination.title)).toBeVisible();
}

/**
 * platform/candidate-interface#Admitted while waiting
 * platform/candidate-interface#Name of the organisation
 */
test("a waiting candidate who is admitted is shown the start page, and no attempt starts until Start", async ({
  page,
}) => {
  const examination = await publishedExamination("nothing");
  await waiting(page, examination);

  await admitEvery(examination);

  // The scenario's bound: within 2 seconds.
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    ENGLISH.start.heading(CANDIDATE_NAME),
    { timeout: 2_000 },
  );
  await expect(page.getByText(examination.title)).toBeVisible();
  await expect(page.getByText(ORGANIZATION)).toBeVisible();
  await expect(page).toHaveTitle(new RegExp(` – ${ORGANIZATION}$`));
  await expect(
    page.getByText(
      ENGLISH.waiting.identity(CANDIDATE_NAME, examination.reference),
    ),
  ).toBeVisible();
  await expect(page.getByText(ATTEMPT_STRINGS.en.fromStart)).toBeVisible();
  await expect(page.locator("provatia-item")).toHaveCount(0);
  expect((await entryOf(examination)).attempt_count).toBe(0);
});

/**
 * platform/candidate-interface#Details confirmed and started
 * platform/candidate-interface#Timed test
 */
test("a candidate who presses Start is shown the first item and the test's whole 90 minutes", async ({
  page,
}) => {
  const examination = await publishedExamination("nothing");
  await waiting(page, examination);
  await admitEvery(examination);
  await expect(page.getByText(ATTEMPT_STRINGS.en.fromStart)).toBeVisible();

  await pressStart(page);

  await expect(page.locator("provatia-item [part=body]")).toBeVisible();
  await expect(page.locator('[part="time"]')).toHaveText(
    /^\s*1:(30:00|29:[0-5]\d)\s*$/,
  );
  expect((await entryOf(examination)).attempt_count).toBe(1);
});

/** platform/candidate-interface#Entry of an examination that admits automatically */
test("a candidate of an examination that admits automatically is shown the start page at once, which says whom to tell if the details are not theirs", async ({
  page,
}) => {
  const examination = await publishedExamination("nothing", {
    admittedBy: "automatic",
  });

  await enterCode(page, examination.accessCode);

  await expectPage(page, ENGLISH.start.heading(CANDIDATE_NAME));
  await expect(
    page.getByText(
      ENGLISH.start.automatic.identity(CANDIDATE_NAME, examination.reference),
    ),
  ).toBeVisible();
  await expect(
    page.getByText(ENGLISH.waiting.explanation, { exact: true }),
  ).toHaveCount(0);
  await pressStart(page);
  await expect(page.locator("provatia-item [part=body]")).toBeVisible();
});

/**
 * platform/candidate-interface#Code announced and typed
 * platform/candidate-interface#Code mistyped
 * platform/candidate-interface#Start code on the start page
 */
test("a start code typed beside Start starts the attempt, and one refused is kept, selected, and said to be wrong or not yet released", async ({
  page,
}) => {
  const examination = await publishedExamination("nothing", {
    startCodeMinutes: 15,
  });
  await waiting(page, examination);
  await admitEvery(examination);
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
});

test("a reload the assessment platform does not answer keeps the entry, whose page Try again shows", async ({
  page,
}) => {
  const examination = await publishedExamination("nothing");
  await waiting(page, examination);

  await page.route("**/v1/entry", (route) =>
    route.fulfill({
      status: 503,
      contentType: "application/problem+json",
      body: JSON.stringify({
        type: "about:blank",
        title: "Service Unavailable",
        status: 503,
        code: "temporarily_unavailable",
        detail: "The assessment platform is unavailable.",
      }),
    }),
  );
  await page.reload();
  await expectPage(page, ENGLISH.unanswered.title);

  await page.unroute("**/v1/entry");
  await page.getByRole("button", { name: ENGLISH.entry.retry }).click();
  await expectPage(page, ENGLISH.waiting.heading(CANDIDATE_NAME));
  await expect(page.getByText(examination.title)).toBeVisible();
});

/** platform/candidate-interface#Examination with an end */
test("an examination that ends in 20 minutes shows them, and not the test's 90 minutes", async ({
  page,
}) => {
  const examination = await publishedExamination("nothing", {
    endsAt: new Date(Date.now() + 1_200_000),
  });
  await waiting(page, examination);
  await admitEvery(examination);
  await pressStart(page);
  await expect(page.locator("provatia-item [part=body]")).toBeVisible();

  await expect(page.locator('[part="time"]')).toHaveText(
    /^\s*(20:00|19:[0-5]\d)\s*$/,
  );
});
