import { mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { chromium, expect, test } from "@playwright/test";
import { openHostPage } from "@provatia/browser-testing/host-page";
import {
  deliverPackage,
  startAttempt,
  TEMPLATES,
} from "@provatia/kernel-testing/management";

import {
  answerSum,
  choose,
  endTest,
  moveNext,
  sumOperands,
} from "./player-page.ts";

/** The files under `directory` that hold `text`. */
function filesHolding(directory: string, text: string): string[] {
  return readdirSync(directory, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile())
    .map((entry) => join(entry.parentPath, entry.name))
    .filter((file) => readFileSync(file).includes(text));
}

/**
 * kernel/api-conventions#Computer shared after an attempt
 *
 * The browser has a profile on disk, as a person's has, and is closed
 * before its cache is read, since it writes the cache by then. That the
 * cache holds an asset, which it may, shows that it is the cache.
 */
test("a candidate who ends an attempt and goes back leaves no answer of the kernel but assets in the browser's cache", async ({
  baseURL,
}) => {
  const delivery = await deliverPackage(TEMPLATES);
  const { candidateSessionToken } = await startAttempt(
    delivery,
    `shared-${Date.now()}`,
  );
  const profile = mkdtempSync(join(tmpdir(), "provatia-profile-"));
  const browser = await chromium.launchPersistentContext(profile, {
    ...(baseURL === undefined ? {} : { baseURL }),
  });
  try {
    const page = await browser.newPage();
    await openHostPage(page, candidateSessionToken);
    const { a, b } = await sumOperands(page);
    await answerSum(page, candidateSessionToken, a + b + 1);
    await page.reload();
    await sumOperands(page);
    await moveNext(page);
    await expect(
      page.getByText("How many moons does Mars have?"),
    ).toBeVisible();
    await choose(page, "Two");
    await endTest(page);
    await page.goto("about:blank");
    await page.goBack();
    // What the test says once it is completed.
    await expect(page.getByRole("heading", { name: "Done." })).toBeVisible();
    await browser.close();

    const cache = join(profile, "Default", "Cache");
    // An entry names the address its answer came from.
    expect(filesHolding(cache, "/v1/assets/")).not.toEqual([]);
    expect(filesHolding(cache, "/v1/attempts/")).toEqual([]);
    expect(filesHolding(cache, "/v1/candidate-session")).toEqual([]);
  } finally {
    // A browser still open writes to its profile while that is removed.
    await browser.close();
    rmSync(profile, { recursive: true });
  }
});
