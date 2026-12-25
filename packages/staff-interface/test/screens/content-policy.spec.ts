import { expect } from "@playwright/test";
import {
  expectNoFrameOf,
  expectScriptBlocked,
} from "@provatia/browser-testing/another-origin";

import { test } from "./support.ts";

/** platform/staff-interface#Staff interface in a frame */
test("a page of another origin cannot show the staff interface in a frame", async ({
  page,
  baseURL,
}) => {
  await expectNoFrameOf(page, `${baseURL ?? ""}/`, "#root");
});

/** platform/staff-interface#Script of another origin */
test("a script of another origin a page of the staff interface is made to load is blocked", async ({
  page,
}) => {
  await page.goto("/");
  await expect(page.locator("#root > *").first()).toBeVisible();
  await expectScriptBlocked(page);
});
