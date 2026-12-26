/**
 * Serves the assessment platform, with the builds of both interfaces, on
 * the port the Playwright configuration chose, and makes the directory that
 * the runs in a browser write their results to. Returns the teardown, which
 * removes it.
 */
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { runPort } from "@provatia/browser-testing/ports";
import { startPlatform } from "@provatia/platform-testing/platform";

export default async function setup(): Promise<() => Promise<void>> {
  const stop = await startPlatform(
    await runPort("PROVATIA_PLATFORM_TEST_PORT"),
  );
  const results = mkdtempSync(join(tmpdir(), "provatia-simulations-"));
  process.env["PROVATIA_SIMULATION_RESULTS"] = results;
  return async () => {
    await stop();
    rmSync(results, { recursive: true });
  };
}
