/**
 * Serves the assessment platform, with the builds of both interfaces, on
 * the port the Playwright configuration chose. Returns the teardown, which
 * also removes the results of the runs in a browser.
 */
import { rmSync } from "node:fs";

import { startPlatform } from "@provatia/platform-testing/platform";

export default async function setup(): Promise<() => Promise<void>> {
  const stop = await startPlatform(
    process.env["PROVATIA_PLATFORM_TEST_PORT"] ?? "",
  );
  return async () => {
    await stop();
    rmSync(process.env["PROVATIA_SIMULATION_RESULTS"] ?? "", {
      recursive: true,
      force: true,
    });
  };
}
