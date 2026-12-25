/**
 * Serves the assessment platform, with the builds of both interfaces, on
 * the port the Playwright configuration chose. Returns the teardown.
 */
import { startPlatform } from "@provatia/platform-testing/platform";

export default function setup(): Promise<() => Promise<void>> {
  return startPlatform(process.env["PROVATIA_PLATFORM_TEST_PORT"] ?? "");
}
