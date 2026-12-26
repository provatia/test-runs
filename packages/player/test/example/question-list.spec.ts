/**
 * The list of questions, whose code loads after the first question, asked for
 * before that code is there, in the bundle as a page loads it.
 */
import { expect, type Page, test } from "@playwright/test";
import { startAttemptOf } from "@provatia/kernel-testing/management";
import { PLANETS } from "@provatia/kernel-testing/test-packages";
import { INDONESIAN } from "@provatia/player-components/locales";
import { openHostPage } from "@provatia/player-testing/host-page";

/** The chunk that holds the code of the list. */
const LIST_CHUNK = /\/bundle\/assets\/question-list-[\w-]+\.js$/;

/** What the candidate is told of the list in the language of the page. */
const { loading: LOADING, unloaded: UNLOADED } = INDONESIAN.strings.progress;

/** Opens an attempt on `page`, and gives what the tests press and read. */
async function opened(page: Page) {
  const { candidateSessionToken } = await startAttemptOf(PLANETS);
  await openHostPage(page, candidateSessionToken);
  const place = page.locator('provatia-progress [part="place"]');
  await expect(place).toBeVisible();
  return {
    place,
    told: page.locator('provatia-progress [role="status"]'),
    list: page.locator('provatia-progress [part="list"]'),
    choice: page.locator("[data-choice-identifier]").first(),
  };
}

/** player/shell#List asked for before it has loaded */
test("the list asked for before it has loaded says so, lets the candidate answer, and opens by itself", async ({
  page,
}) => {
  const { promise: arrived, resolve: arrive } =
    Promise.withResolvers<undefined>();
  await page.route(LIST_CHUNK, async (route) => {
    await arrived;
    await route.continue();
  });
  const { place, told, list, choice } = await opened(page);
  await place.click();
  await expect(told).toHaveText(LOADING);
  // By the keyboard, since WebKit gives a control that is clicked no focus.
  await choice.press("Space");
  await expect(place).toContainText("1 dijawab");
  await expect(list).toHaveCount(0);
  arrive(undefined);
  await expect(list).toBeVisible();
  await expect(told).toBeEmpty();
  // The candidate answers, and keeps the focus there.
  await expect(choice).toBeFocused();
});

/** player/shell#List no longer wanted */
test("Escape while the list loads takes back that it was asked for, and it stays closed once it has loaded", async ({
  page,
}) => {
  const { promise: arrived, resolve: arrive } =
    Promise.withResolvers<undefined>();
  await page.route(LIST_CHUNK, async (route) => {
    await arrived;
    await route.continue();
  });
  const { place, told, list } = await opened(page);
  await place.press("Enter");
  await expect(told).toHaveText(LOADING);
  await page.keyboard.press("Escape");
  await expect(told).toBeEmpty();
  const loaded = page.waitForResponse(LIST_CHUNK);
  arrive(undefined);
  await (await loaded).finished();
  await expect(list).toHaveCount(0);
  await place.press("Enter");
  await expect(list).toBeVisible();
});

/** player/shell#List that does not load */
test("the list that did not load says so, and the next press opens it", async ({
  page,
}) => {
  await page.route(LIST_CHUNK, (route) => route.abort());
  const { place, told, list, choice } = await opened(page);
  await place.click();
  await expect(told).toHaveText(UNLOADED);
  await choice.click();
  await expect(told).toBeEmpty();
  await place.click();
  await expect(told).toHaveText(UNLOADED);
  await page.unroute(LIST_CHUNK);
  await place.click();
  await expect(list.locator("[aria-current]")).toBeFocused();
  await expect(told).toBeEmpty();
});

/** player/shell#List that does not load */
test("the list that did not load opens by itself once the network is back", async ({
  context,
  page,
}) => {
  await page.route(LIST_CHUNK, (route) => route.abort());
  const { place, told, list } = await opened(page);
  await context.setOffline(true);
  await place.click();
  await expect(told).toHaveText(UNLOADED);
  await page.unroute(LIST_CHUNK);
  await context.setOffline(false);
  await expect(list).toBeVisible();
  await expect(told).toBeEmpty();
});
