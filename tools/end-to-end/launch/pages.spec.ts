/**
 * The pages that the LTI tool draws itself, each operated with a keyboard
 * alone in a narrow window.
 */
import { expect, type Page, test } from "@playwright/test";
import { layoutFailures } from "@provatia/browser-testing/layout";

import { type Hand, keyboard } from "../steps/hands.ts";
import { learningPlatformUrl, REVIEWED_RESOURCE_LINK } from "./addresses.ts";
import { completePlanets } from "./planets.ts";

test.use({ viewport: { width: 320, height: 640 } });

/** Begins in `page` what the learning platform's `path` begins for `parameters`. */
async function begin(
  page: Page,
  path: "/launch" | "/deep-linking",
  parameters: Record<string, string>,
): Promise<void> {
  const address = new URL(path, learningPlatformUrl());
  address.search = new URLSearchParams(parameters).toString();
  await page.goto(address.href);
}

/**
 * Expects no failure of the screen that `page` shows, in `hand` and in its
 * layout, also where each title is one long word, as the name of a file is.
 */
async function expectAccessible(page: Page, hand: Hand): Promise<void> {
  await hand.checkScreen();
  await page.locator('[lang=""]').evaluateAll((titles) => {
    for (const title of titles) {
      title.textContent = "Kompetensi_literasi_numerasi_kelas_sebelas_2026";
    }
  });
  expect(await layoutFailures(page)).toEqual([]);
}

for (const locale of ["en", "id"]) {
  /** lti/launches#Picker by keyboard */
  test(`an instructor links a test with a keyboard alone, in the locale ${locale}`, async ({
    page,
  }) => {
    const hand = await keyboard(page);
    const user = "instructor-1";
    await begin(page, "/deep-linking", { user, role: "Instructor", locale });
    const form = page.locator('form:has([name="test"])');
    await expect(form).toBeVisible();
    await expectAccessible(page, hand);

    const tests = form.getByRole("radio", { disabled: false });
    await hand.press(tests.first(), "Space");
    await hand.press(form.getByRole("button"));

    await expect(page.getByText("1 links created")).toBeVisible();
  });
}

/** lti/launches#Answers opened by keyboard */
test("a learner who finished the test opens their answers with a keyboard alone", async ({
  page,
}) => {
  const hand = await keyboard(page);
  const launch = {
    user: `learner-${crypto.randomUUID()}`,
    link: REVIEWED_RESOURCE_LINK,
    role: "Learner",
  };
  await begin(page, "/launch", launch);
  await completePlanets(page);
  await begin(page, "/launch", launch);
  const answers = page.getByRole("button", { name: "See your answers" });
  await expect(answers).toBeVisible();
  await expectAccessible(page, hand);

  await hand.press(answers);

  await expect(page.locator("provatia-player")).toBeVisible();
});

/** lti/launches#Refusal in a narrow window */
test("a learner whom the picker refuses reads why in a narrow window", async ({
  page,
}) => {
  const hand = await keyboard(page);
  await begin(page, "/deep-linking", { user: "learner-1", role: "Learner" });
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  await expectAccessible(page, hand);
});
