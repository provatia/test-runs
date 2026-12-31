/**
 * What the entry page does with an access code: one typed, pasted, corrected,
 * or opened in the address of a tab.
 */
import { expect, type Page, test } from "@playwright/test";
import { refusal } from "@provatia/platform-testing/stand-in";

import { ENGLISH } from "../../src/locales/english.ts";
import { expectPage, PAGES } from "../page.ts";
import { answerWith, entered, REFUSED, WAITING } from "./stand-in.ts";
import { CODE, WITH_CODE } from "./states.ts";

/** The answers to an access code that no entry has. */
const UNKNOWN = { "POST /v1/entry": refusal(422, "unknown_access_code") };

/** The answers to the access code of an entry that waits. */
const ACCEPTED = { "POST /v1/entry": entered(WAITING) };

/** The field of the access code on `page`. */
const fieldOf = (page: Page) => page.getByLabel(ENGLISH.entry.accessCode);

/** Expects `page` to have accepted the code, and its address to hold none. */
async function expectWaiting(page: Page): Promise<void> {
  await expectPage(page, ENGLISH.waiting.heading(WAITING.name));
  expect(new URL(page.url()).hash).toBe("");
}

/** platform/candidate-interface#Code that enters itself */
test("an access code typed in small letters shows in groups and enters by itself, as one pasted with hyphens does", async ({
  page,
}) => {
  const sent: unknown[] = [];
  page.on("request", (request) => {
    if (request.method() === "POST") {
      sent.push(request.postDataJSON());
    }
  });
  await answerWith(page, ACCEPTED);
  await page.goto(PAGES);
  await expect(fieldOf(page)).toBeFocused();

  await page.keyboard.type("7k3m9qx2t4h");
  await expect(fieldOf(page)).toHaveValue("7K3M 9QX2 T4H");
  expect(sent).toEqual([]);
  await page.keyboard.type("w");
  await expectWaiting(page);

  await page.evaluate(() => sessionStorage.clear());
  await page.goto(PAGES);
  await fieldOf(page).fill("7K3M-9QX2-T4HW");
  await expectWaiting(page);
  expect(sent).toEqual([{ access_code: CODE }, { access_code: CODE }]);
});

/** platform/candidate-interface#Mistake in the code */
test("a mistake in the access code is told under the field, which keeps it, selected, and a correction in its middle enters by itself", async ({
  page,
}) => {
  await answerWith(page, UNKNOWN);
  await page.goto(PAGES);
  const field = fieldOf(page);
  await field.fill("7K3M9XX2T4HW");

  await expect(page.getByText(ENGLISH.entry.unknownCode)).toBeVisible();
  await expect(field).toHaveAttribute("aria-invalid", "true");
  await expect(field).toHaveValue("7K3M 9XX2 T4HW");
  await expect(field).toBeFocused();
  expect(
    await field.evaluate((input: HTMLInputElement) => [
      input.selectionStart,
      input.selectionEnd,
    ]),
  ).toEqual([0, 14]);

  await answerWith(page, ACCEPTED);
  await field.evaluate((input: HTMLInputElement) => {
    input.setSelectionRange(6, 6);
  });
  await page.keyboard.press("Delete");
  await expect(field).toHaveValue("7K3M 9X2T 4HW");
  const corrected = page.waitForRequest(
    (request) => request.method() === "POST",
  );
  await page.keyboard.type("Q");
  expect((await corrected).postDataJSON()).toEqual({ access_code: CODE });
  await expectWaiting(page);
});

/**
 * platform/candidate-interface#Page left open until the turn
 * platform/candidate-interface#Device whose clock is wrong
 */
test("the wait for a turn goes down each minute while the page is open, by the platform's clock, in no status, and the field keeps the focus", async ({
  page,
}) => {
  await page.clock.install({ time: "2027-01-16T06:25:20+07:00" });
  await answerWith(page, {});
  await page.route("**/v1/entry", (route) =>
    route.fulfill({
      status: 409,
      contentType: "application/problem+json",
      headers: { Date: "Fri, 15 Jan 2027 22:25:20 GMT" },
      json: refusal(409, "examination_not_open", {
        opens_at: "2027-01-16T07:00:00+07:00",
        room: "Lab 2",
      }),
    }),
  );
  await page.goto(WITH_CODE);
  const line = page.locator("#ahead");
  const { begins } = ENGLISH.entry;
  await expect(line).toHaveText(begins("in 1 hour 35 minutes"));
  await expect(fieldOf(page)).toHaveAccessibleDescription(
    `${ENGLISH.entry.description} ${begins("in 1 hour 35 minutes")}`,
  );
  await expect(page.getByRole("status").filter({ has: line })).toHaveCount(0);
  await page.keyboard.press("Tab");
  const retry = page.getByRole("button", { name: ENGLISH.entry.retry });
  await expect(retry).toBeFocused();
  for (const [minutes, wait] of [
    [1, "in 1 hour 34 minutes"],
    [84, "in 10 minutes"],
    [9, "in 1 minute"],
    [1, "now"],
  ] as const) {
    await page.clock.runFor(minutes * 60_000);
    await expect(line).toHaveText(begins(wait));
  }
  await expect(retry).toBeFocused();
});

/** platform/candidate-interface#Clock set right before a turn */
test("the wait for a turn stays as it was once the device's clock is set, until the platform has told its time", async ({
  page,
}) => {
  // The device's clock is 3 hours behind the platform's, and then right.
  await page.clock.install({ time: "2027-01-16T03:25:20+07:00" });
  await answerWith(page, {});
  await page.route("**/v1/entry", (route) =>
    route.fulfill({
      status: 409,
      contentType: "application/problem+json",
      headers: { Date: "Fri, 15 Jan 2027 22:25:20 GMT" },
      json: refusal(409, "examination_not_open", {
        opens_at: "2027-01-16T07:00:00+07:00",
      }),
    }),
  );
  await page.goto(WITH_CODE);
  const line = page.locator("#ahead");
  const { begins } = ENGLISH.entry;
  await expect(line).toHaveText(begins("in 1 hour 35 minutes"));

  const heads: string[] = [];
  let isAway = true;
  await page.route(PAGES, (route, request) => {
    heads.push(request.method());
    return isAway
      ? route.abort()
      : route.fulfill({ headers: { Date: "Fri, 15 Jan 2027 22:27:20 GMT" } });
  });
  await page.clock.setSystemTime("2027-01-16T06:25:20+07:00");
  await page.clock.runFor(60_000);
  await expect.poll(() => heads).toEqual(["HEAD"]);
  await expect(line).toHaveText(begins("in 1 hour 35 minutes"));
  isAway = false;
  await page.clock.runFor(60_000);
  await expect(line).toHaveText(begins("in 1 hour 33 minutes"));
  await page.clock.runFor(60_000);
  await expect(line).toHaveText(begins("in 1 hour 32 minutes"));
  expect(heads).toEqual(["HEAD", "HEAD"]);
});

/** platform/candidate-interface#Code that could not be checked */
test("a code that could not be checked stands in its field, not marked as wrong, with why above Try again", async ({
  page,
}) => {
  await answerWith(page, {
    "POST /v1/entry": refusal(503, "temporarily_unavailable"),
  });
  await page.goto(WITH_CODE);

  const notice = page.locator(".provatia-notice");
  await expect(notice).toHaveText(ENGLISH.entry.unavailable);
  await expect(fieldOf(page)).not.toHaveAttribute("aria-invalid");
  await expect(fieldOf(page)).toHaveValue("7K3M 9QX2 T4HW");
  await answerWith(page, ACCEPTED);
  const retry = notice.locator("+ button");
  await expect(retry).toHaveText(ENGLISH.entry.retry);
  await retry.click();
  await expectWaiting(page);
});

test("an access code opened in a tab that shows the entry page, or whose candidate has done, enters, and the entry page after it keeps none", async ({
  page,
}) => {
  await answerWith(page, UNKNOWN);
  await page.goto(PAGES);
  await fieldOf(page).fill("7K3M");
  await page.goto(`${PAGES}#0000AAAA0000`);
  await expect(page.getByText(ENGLISH.entry.unknownCode)).toBeVisible();
  await expect(fieldOf(page)).toHaveValue("0000 AAAA 0000");
  expect(new URL(page.url()).hash).toBe("");

  await answerWith(page, { ...ACCEPTED, "GET /v1/entry": REFUSED });
  await page.goto(WITH_CODE);
  await expectPage(page, ENGLISH.refused.title);
  await page.getByRole("button", { name: ENGLISH.toEntry }).click();
  await expectPage(page, ENGLISH.entry.title);
  await expect(fieldOf(page)).toHaveValue("");

  await page.goto(WITH_CODE);
  await expectPage(page, ENGLISH.refused.title);
  await answerWith(page, { ...ACCEPTED, "GET /v1/entry": "never" });
  await page.goto(WITH_CODE);
  await expectWaiting(page);
});

/** platform/candidate-interface#Code opened in the tab of an entry */
test("an access code opened in a tab that holds an entry is sent nowhere, and the page says whose it is until its candidate goes on", async ({
  page,
}) => {
  await answerWith(page, { ...ACCEPTED, "GET /v1/entry": "never" });
  await page.goto(WITH_CODE);
  await expectWaiting(page);

  const sent: string[] = [];
  page.on("request", (request) => {
    if (request.method() === "POST") {
      sent.push(new URL(request.url()).pathname);
    }
  });
  const dialog = page.getByRole("alertdialog", {
    name: ENGLISH.otherCode.title(WAITING.name),
  });
  const goOn = dialog.getByRole("button", {
    name: ENGLISH.otherCode.goOn(WAITING.name),
  });
  for (const leave of [
    () => goOn.click(),
    () => page.keyboard.press("Escape"),
  ]) {
    await page.goto(`${PAGES}#0000AAAA0000`);
    await expect(dialog).toHaveAccessibleDescription(
      ENGLISH.otherCode.explanation,
    );
    await expect(goOn).toBeFocused();
    await leave();
    await expect(dialog).toHaveCount(0);
    await expectWaiting(page);
  }
  // Sent after whatever the address had the page send.
  await page.evaluate(() => {
    void fetch("/last", { method: "POST" });
  });
  await expect.poll(() => sent.at(-1)).toBe("/last");
  expect(sent).toEqual(["/last"]);
});

/** platform/candidate-interface#Code opened in the tab of an entry */
test("a page loaded with another access code in a tab that holds an entry says whose it is, and no more once the entry has ended", async ({
  page,
}) => {
  await answerWith(page, { ...ACCEPTED, "GET /v1/entry": WAITING });
  await page.goto(WITH_CODE);
  await expectWaiting(page);
  await page.goto("about:blank");
  await page.goto(`${PAGES}#0000AAAA0000`);
  const dialog = page.getByRole("alertdialog");
  await expect(dialog).toBeVisible();

  await answerWith(page, { ...ACCEPTED, "GET /v1/entry": REFUSED });
  await expectPage(page, ENGLISH.refused.title);
  await expect(dialog).toHaveCount(0);
  await page.getByRole("button", { name: ENGLISH.toEntry }).click();
  await answerWith(page, { ...ACCEPTED, "GET /v1/entry": "never" });
  await fieldOf(page).fill(CODE);
  await expectWaiting(page);
  await expect(dialog).toHaveCount(0);
});

test("the pages have a phone's window give way to its keyboard", async ({
  page,
}) => {
  await answerWith(page, {});
  await page.goto(PAGES);
  await expect(page.locator("meta[name=viewport]")).toHaveAttribute(
    "content",
    /\binteractive-widget=resizes-content\b/,
  );
});

test("a candidate whose browser keeps nothing for a site enters and waits all the same", async ({
  page,
}) => {
  await page.addInitScript(() => {
    Object.defineProperty(window, "sessionStorage", {
      get: () => {
        throw new DOMException("Access is denied", "SecurityError");
      },
    });
  });
  await answerWith(page, ACCEPTED);
  await page.goto(WITH_CODE);
  await expectWaiting(page);
});
