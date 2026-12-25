import { expect, test } from "@playwright/test";
import { planetsItems } from "@provatia/kernel-testing/planets-package";

import { learningPlatformUrl, RESOURCE_LINK } from "./addresses.ts";

/** What the first item of the planets test asks. */
function firstPrompt(): string {
  const [first] = planetsItems();
  if (first === undefined) {
    throw new Error("the planets test has no item");
  }
  return first.prompt;
}

/**
 * lti/messages#Launch through postMessage storage
 * lti/launches#Player in the language of the launch
 */
test("a learner launched in a frame of the learning platform's page, through its postMessage storage, sees the player in the launch's language without a cookie of the tool", async ({
  context,
  page,
}) => {
  const framed = new URL("/framed-launch", learningPlatformUrl());
  framed.search = new URLSearchParams([
    ["user", `learner-${crypto.randomUUID()}`],
    ["link", RESOURCE_LINK],
    ["role", "Learner"],
    ["locale", "id"],
  ]).toString();
  // As in a browser that refuses the cookies of a frame, the learning
  // platform's page is the only place that keeps the login's state.
  await context.route("**/authorize?*", async (route) => {
    await context.clearCookies();
    await route.continue();
  });
  await page.goto(framed.href);

  const tool = page.frameLocator('iframe[name="tool"]');
  await expect(tool.getByText(firstPrompt(), { exact: true })).toBeVisible();
  await expect(tool.locator("html")).toHaveAttribute("lang", "id");
  await expect(tool.getByRole("button", { name: "Lanjut" })).toBeVisible();
  expect(await context.cookies()).toEqual([]);
});

/** lti/messages#Launch in a tab of its own */
test("a learner whose learning platform offers postMessage storage sees the player in a tab that no page framed or opened", async ({
  page,
}) => {
  const launch = new URL("/launch", learningPlatformUrl());
  launch.search = new URLSearchParams([
    ["user", `learner-${crypto.randomUUID()}`],
    ["link", RESOURCE_LINK],
    ["role", "Learner"],
    ["storage_target", "_parent"],
  ]).toString();
  await page.goto(launch.href);
  await expect(page.getByText(firstPrompt(), { exact: true })).toBeVisible();
});
