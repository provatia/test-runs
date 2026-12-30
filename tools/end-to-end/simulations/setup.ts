/**
 * Serves the assessment platform, with the builds of both interfaces, on
 * the port the Playwright configuration chose. Returns the teardown, which
 * fails where a verdict of a programme taken names a run that none of its
 * tests performed.
 */
import { mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { runPort } from "@provatia/browser-testing/ports";
import { startPlatform } from "@provatia/platform-testing/platform";

import { VERDICTS } from "./steps/verdicts.ts";

export default async function setup(): Promise<() => Promise<void>> {
  const stop = await startPlatform(
    await runPort("PROVATIA_PLATFORM_TEST_PORT"),
  );
  // A file for each programme taken, a run on each of its lines.
  const runs = mkdtempSync(join(tmpdir(), "provatia-simulations-"));
  process.env["PROVATIA_SIMULATION_RUNS"] = runs;
  return async () => {
    await stop();
    const missing = readdirSync(runs).flatMap((programme) => {
      const performed = readFileSync(join(runs, programme), "utf8").split("\n");
      return VERDICTS.missing(programme, performed).map(
        (name) => `${programme}: no test performed the run "${name}"`,
      );
    });
    rmSync(runs, { recursive: true });
    if (missing.length > 0) {
      throw new Error(missing.join("\n"));
    }
  };
}
