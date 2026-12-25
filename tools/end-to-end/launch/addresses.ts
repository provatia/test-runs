/**
 * Where the test learning platform of a run listens, which the setup tells
 * the test, and the resource links the tests launch.
 */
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
