/**
 * Serves the assessment platform, with the builds of both interfaces, on
 * the port the Playwright configuration chose. Returns the teardown.
 */
import { runPort } from "@provatia/browser-testing/ports";
import { startPlatform } from "@provatia/platform-testing/platform";

export default async function setup(): Promise<() => Promise<void>> {
  return startPlatform(await runPort("PROVATIA_PLATFORM_TEST_PORT"));
}
