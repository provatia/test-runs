/**
 * The test learning platform of a run: where it listens, which the setup
 * tells the test, its resource links, and what a page begins there.
 */
import type { Page } from "@playwright/test";
import { requiredEnvironmentVariable } from "@provatia/kernel-testing/environment";

/**
 * The environment variable the setup sets to the learning platform's URL.
 * Playwright's workers inherit the environment the setup leaves.
 */
export const LEARNING_PLATFORM_URL_VARIABLE = "PROVATIA_TEST_PLATFORM_URL";

/** The resource link bound to a delivery of the planets test. */
export const RESOURCE_LINK = "link-1";

/**
 * The resource link bound to a delivery of the planets test that shows a
 * completed attempt's answers.
 */
export const REVIEWED_RESOURCE_LINK = "link-reviewed";

/**
 * The resource link bound to a delivery of the player guide's portable
 * custom interaction, `content/moons/`.
 */
export const PORTABLE_RESOURCE_LINK = "link-portable";

/** The URL of the test learning platform the setup started. */
export function learningPlatformUrl(): string {
  return requiredEnvironmentVariable(
    LEARNING_PLATFORM_URL_VARIABLE,
    "the URL of the test learning platform, which `setup.ts` does",
  );
}

/** The name of a learner whom no other test launches. */
export function newLearner(): string {
  return `learner-${crypto.randomUUID()}`;
}

/**
 * Opens in `page` what `path` of the learning platform at `platform` begins
 * for `parameters`: a launch, one in a frame of its own page, or the choice
 * of a link.
 */
export async function begin(
  page: Page,
  path: "/launch" | "/framed-launch" | "/deep-linking",
  parameters: Readonly<Record<string, string>>,
  platform = learningPlatformUrl(),
): Promise<void> {
  const address = new URL(path, platform);
  address.search = new URLSearchParams(parameters).toString();
  await page.goto(address.href);
}
