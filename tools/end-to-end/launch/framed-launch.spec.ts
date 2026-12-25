import {
  type BrowserContext,
  expect,
  type FrameLocator,
  type Page,
  test,
} from "@playwright/test";
import { planetsItems } from "@provatia/kernel-testing/planets-package";

import {
  learningPlatformUrl,
  RESOURCE_LINK,
  REVIEWED_RESOURCE_LINK,
} from "./addresses.ts";
import { completePlanets } from "./planets.ts";

/** What the first item of the planets test asks. */
function firstPrompt(): string {
  const [first] = planetsItems();
  if (first === undefined) {
    throw new Error("the planets test has no item");
  }
  return first.prompt;
}

/**
 * Has `context` keep no cookie of the tool from a login to its launch, as a
 * browser that refuses the cookies of a frame.
 */
async function keepNoCookie(context: BrowserContext): Promise<void> {
  await context.route("**/authorize?*", async (route) => {
    await context.clearCookies();
    await route.continue();
  });
}

/**
 * Launches the learner `user` into `link` in a frame of the learning
 * platform's page `page`, in Indonesian, and returns the frame. The page is
 * the only place that keeps the login's state.
 */
async function launchFramed(
  page: Page,
  user: string,
  link: string,
): Promise<FrameLocator> {
  const framed = new URL("/framed-launch", learningPlatformUrl());
  framed.search = new URLSearchParams([
    ["user", user],
    ["link", link],
    ["role", "Learner"],
    ["locale", "id"],
  ]).toString();
  await keepNoCookie(page.context());
  await page.goto(framed.href);
  return page.frameLocator('iframe[name="tool"]');
}

/**
 * lti/messages#Launch through postMessage storage
 * lti/launches#Player in the language of the launch
 */
test("a learner launched in a frame of the learning platform's page, through its postMessage storage, sees the player in the launch's language without a cookie of the tool", async ({
  context,
  page,
}) => {
  const user = `learner-${crypto.randomUUID()}`;
  const tool = await launchFramed(page, user, RESOURCE_LINK);
  await expect(tool.getByText(firstPrompt(), { exact: true })).toBeVisible();
  await expect(tool.locator("html")).toHaveAttribute("lang", "id");
  await expect(tool.getByRole("button", { name: "Lanjut" })).toBeVisible();
  expect(await context.cookies()).toEqual([]);
});

/**
 * lti/launches#Finished quiz opened again
 * lti/launches#Answers seen again
 */
test("a learner who finished the test opens it again in such a frame, and sees their answers", async ({
  context,
  page,
}) => {
  const user = `learner-${crypto.randomUUID()}`;
  const launch = new URL("/launch", learningPlatformUrl());
  launch.search = new URLSearchParams([
    ["user", user],
    ["link", REVIEWED_RESOURCE_LINK],
    ["role", "Learner"],
  ]).toString();
  await page.goto(launch.href);
  await completePlanets(page);

  const tool = await launchFramed(page, user, REVIEWED_RESOURCE_LINK);
  await expect(
    tool.getByText("Anda sudah mengerjakan ini sekali.", { exact: true }),
  ).toBeVisible();
  await tool.getByRole("button", { name: "Lihat jawaban Anda" }).click();
  await expect(tool.getByText(firstPrompt(), { exact: true })).toBeVisible();
  await expect(tool.getByRole("radio", { checked: true })).toHaveCount(
    planetsItems().length,
  );
  expect(await context.cookies()).toEqual([]);
});

/**
 * lti/messages#Login framed by another site
 *
 * The page answers what it is told as the learning platform's does, and has
 * another origin by the name of its host.
 */
test("a page of another site that frames a login is told nothing of it", async ({
  page,
}) => {
  const elsewhere = new URL("/framed-launch", learningPlatformUrl());
  elsewhere.hostname = "localhost";
  elsewhere.search = new URLSearchParams([
    ["user", "learner-1"],
    ["link", RESOURCE_LINK],
    ["role", "Learner"],
  ]).toString();
  await page.addInitScript(() => {
    addEventListener("message", () => {
      document.title = "Told";
    });
  });
  const goesOn = page.waitForRequest("**/authorize?*");
  await page.goto(elsewhere.href);
  await goesOn;
  await expect(page).toHaveTitle("Course");
});

/** Launches a learner in `page`, a tab that no page framed or opened. */
async function launchInTab(page: Page): Promise<void> {
  const launch = new URL("/launch", learningPlatformUrl());
  launch.search = new URLSearchParams([
    ["user", `learner-${crypto.randomUUID()}`],
    ["link", RESOURCE_LINK],
    ["role", "Learner"],
    ["storage_target", "_parent"],
  ]).toString();
  await page.goto(launch.href);
}

/** lti/messages#Launch in a tab of its own */
test("a learner whose learning platform offers postMessage storage sees the player in a tab that no page framed or opened", async ({
  page,
}) => {
  await launchInTab(page);
  await expect(page.getByText(firstPrompt(), { exact: true })).toBeVisible();
});

/** lti/messages#State held nowhere */
test("a learner whose browser keeps no cookie reads what to do in such a tab", async ({
  page,
}) => {
  await keepNoCookie(page.context());
  await launchInTab(page);
  await expect(page.getByRole("alert")).toContainText(
    "allow cookies for this tool, or open the link in a new tab",
  );
  await expect(page).toHaveTitle("The assessment cannot be opened");
});
