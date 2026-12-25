/** The reference simulations of `programmes/`, written as a test asks. */
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

/** The root of the repository, from which the writer reads the sheets. */
const ROOT = fileURLToPath(new URL("../../../", import.meta.url));

/**
 * The outcomes by which the owner of the programme `programme` ranks
 * candidates, each breaking the ties of those before, as its format sheet
 * says.
 */
export function rankOutcomes(programme: string): readonly string[] {
  const sheet = JSON.parse(
    readFileSync(join(ROOT, "programmes", programme, "format.json"), "utf8"),
  ) as { readonly rank: { readonly order: readonly string[] } };
  return sheet.rank.order;
}

/** Timeout of writing one simulation. */
const WRITE_TIMEOUT_MILLISECONDS = 30_000;

/** What this process has written, removed as it ends. */
let directory: string | undefined;

/**
 * Writes the reference simulation of `programme` from its format sheet, and
 * returns its directory: `package/`, and `cohort-scores.json` where its
 * examinations state cohort scores.
 */
export function writeSimulation(programme: string): URL {
  if (directory === undefined) {
    const made = mkdtempSync(join(tmpdir(), "provatia-simulations-"));
    process.on("exit", () => {
      rmSync(made, { recursive: true, force: true });
    });
    directory = made;
  }
  execFileSync(
    "target/debug/provatia-programmes",
    ["write-simulations", directory, programme],
    {
      cwd: ROOT,
      stdio: ["ignore", "ignore", "inherit"],
      timeout: WRITE_TIMEOUT_MILLISECONDS,
    },
  );
  return pathToFileURL(`${directory}/${programme}/`);
}
