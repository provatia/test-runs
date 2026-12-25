import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

import { expect, test } from "@playwright/test";

/** The root of the repository, from which the programs are run. */
const ROOT = fileURLToPath(new URL("../../../", import.meta.url));

/**
 * programmes/coverage#Demand recorded met that the run does not show
 * programmes/coverage#Demand recorded unmet that the run now shows
 */
test("every verdict of every testing programme agrees with its scripts and its runs in a browser", () => {
  const judged = spawnSync(
    "target/debug/provatia-programmes",
    [
      "run",
      "--browser",
      process.env["PROVATIA_SIMULATION_RESULTS"] ?? "",
      "--",
      "target/debug/provatia-runtime-adapter",
    ],
    { cwd: ROOT, encoding: "utf8" },
  );
  expect(judged.error).toBeUndefined();
  expect(judged.stdout).toContain("verdicts not borne out: 0");
  expect(judged.status, judged.stdout + judged.stderr).toBe(0);
});
