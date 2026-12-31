import { expect, type Page, test } from "@playwright/test";
import { startAttemptOf } from "@provatia/kernel-testing/management";
import { activated, pnpDocument } from "@provatia/kernel-testing/pnp-document";
import { PLANETS } from "@provatia/kernel-testing/test-packages";
import { endTest } from "@provatia/player-testing/end-test";
import { openHostPage } from "@provatia/player-testing/host-page";
import { storedSaves } from "@provatia/player-testing/indexed-db";

/** A PNP document that turns notes on. */
const NOTES = pnpDocument(activated("note-taking-on-screen"));

/**
 * Highlights, with the keyboard alone, the words of the first item from
 * the word at `from` to the word at `to`, counted from 0.
 */
async function highlightWords(
  page: Page,
  from: number,
  to: number,
): Promise<void> {
  await page.getByRole("button", { name: "Highlight", exact: true }).click();
  await expect(page.locator('[role="application"]')).toBeFocused();
  await page.keyboard.press("Home");
  for (let word = 0; word < from; word += 1) {
    await page.keyboard.press("ArrowRight");
  }
  for (let word = from; word < to; word += 1) {
    await page.keyboard.press("Shift+ArrowRight");
  }
  await page.keyboard.press("Enter");
}

/** The texts `page` shows highlighted. */
function highlighted(page: Page) {
  return page.locator("mark[data-provatia-highlight]");
}

/** player/attempt-controller#Highlights over a reload */
test("a highlight and its note are shown again after the page is reloaded", async ({
  page,
}) => {
  const { candidateSessionToken } = await startAttemptOf(PLANETS, {
    pnpDocument: NOTES,
  });
  await openHostPage(page, candidateSessionToken);
  await highlightWords(page, 0, 1);
  await expect(highlighted(page)).toHaveText(["Which planet"]);
  await page.keyboard.press("Enter");
  await page.getByRole("textbox", { name: "Note" }).fill("Check the year");
  await page.keyboard.press("Escape");
  await page.reload();
  await expect(highlighted(page)).toHaveText(["Which planet"]);
  await page
    .getByRole("button", { name: "Highlight “Which planet”, with a note" })
    .click();
  await expect(page.getByRole("textbox", { name: "Note" })).toHaveValue(
    "Check the year",
  );
});

test("highlights made in two pages of one attempt are both held, and shown once a page is reloaded", async ({
  context,
}) => {
  const { candidateSessionToken } = await startAttemptOf(PLANETS);
  const first = await context.newPage();
  await openHostPage(first, candidateSessionToken);
  await highlightWords(first, 0, 0);
  await expect(highlighted(first)).toHaveText(["Which"]);
  // The second page opens once the device holds the first's highlight,
  // which it shows as it opens.
  await expect
    .poll(() => first.evaluate(storedSaves, { store: "highlights" as const }))
    .toHaveLength(1);
  const second = await context.newPage();
  await openHostPage(second, candidateSessionToken);
  await expect(highlighted(second)).toHaveText(["Which"]);
  await highlightWords(second, 2, 2);
  await expect(highlighted(second)).toHaveText(["Which", "is"]);
  await expect(highlighted(first)).toHaveText(["Which"]);
  await first.reload();
  await expect(highlighted(first)).toHaveText(["Which", "is"]);
});

/** player/shell#Highlight whose code does not load at first */
test("a highlight is told of once it is made, also where its code did not load at first", async ({
  page,
}) => {
  const code = "highlight-holding";
  await page.route(`**/${code}*`, (route) => route.abort());
  const { candidateSessionToken } = await startAttemptOf(PLANETS);
  await Promise.all([
    page.waitForEvent("requestfailed", (request) =>
      request.url().includes(code),
    ),
    openHostPage(page, candidateSessionToken),
  ]);
  const told = page.getByRole("status").getByText("Highlighted: Which");
  await Promise.all([
    page.waitForEvent("requestfailed", (request) =>
      request.url().includes(code),
    ),
    highlightWords(page, 0, 0),
  ]);
  await expect(told).toHaveCount(0);
  await page.unroute(`**/${code}*`);
  await highlightWords(page, 0, 0);
  await expect(highlighted(page)).toHaveText(["Which"]);
  await expect(told).toHaveCount(1);
});

/** player/attempt-controller#Highlights of an attempt that ended */
test("ending the attempt leaves no highlight and no note on the device", async ({
  page,
}) => {
  const { candidateSessionToken } = await startAttemptOf(PLANETS, {
    pnpDocument: NOTES,
  });
  await openHostPage(page, candidateSessionToken);
  await highlightWords(page, 0, 1);
  await page.keyboard.press("Enter");
  await page.getByRole("textbox", { name: "Note" }).fill("Check the year");
  const held = () =>
    page.evaluate(storedSaves, { store: "highlights" as const });
  await expect.poll(held).toHaveLength(1);
  await page.keyboard.press("Escape");
  await endTest(page);
  await expect.poll(held).toEqual([]);
});

/** player/shell#Notes after a move to another computer */
test("a candidate who continues on another computer finds there no note of the first, which said so", async ({
  browser,
}) => {
  const { candidateSessionToken } = await startAttemptOf(PLANETS, {
    pnpDocument: NOTES,
  });
  const lab = await browser.newPage();
  await openHostPage(lab, candidateSessionToken);
  await highlightWords(lab, 0, 1);
  await lab.keyboard.press("Enter");
  await expect(
    lab.getByRole("textbox", { name: "Note" }),
  ).toHaveAccessibleDescription(
    "Notes stay on this device. They do not follow the test to another.",
  );
  await lab.getByRole("textbox", { name: "Note" }).fill("Check the year");
  const other = await browser.newPage();
  await openHostPage(other, candidateSessionToken);
  await expect(other.getByText("Which planet is known")).toBeVisible();
  await expect(highlighted(other)).toHaveCount(0);
  await lab.close();
  await other.close();
});
