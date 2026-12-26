/**
 * The runs in a browser of one reference simulation: each shows a demand
 * held or not, and is recorded, passed or failed with what it saw, for the
 * judgement of `verdicts.spec.ts`. A failed run does not fail the test that
 * performs it: the verdict says whether it should. It is printed at once,
 * since a step that fails for the same cause ends the test before the
 * judgement.
 */
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

/**
 * What a failed check saw: its message without colours, up to its call log,
 * and the lines of this suite it came from, the innermost first.
 */
function seen(error: unknown): string {
  if (!(error instanceof Error)) {
    return String(error);
  }
  const message = error.message
    // A Playwright message colours its parts for a terminal.
    // eslint-disable-next-line no-control-regex
    .replace(/\x1b\[[0-9;]*m/g, "")
    .split("Call log:")[0]
    ?.replace(/\s+/g, " ")
    .trim();
  const lines = (error.stack ?? "").matchAll(/[\w.-]+\.ts:\d+(?=:\d+\)?$)/gm);
  const places = [...lines].map(([place]) => place);
  return `${message ?? ""} (${places.join(", ")})`;
}

/** The results of the runs of one testing programme, by their names. */
export class Runs {
  readonly #programme: string;
  readonly #results: Record<string, "passed" | { failed: string }> = {};

  /** The runs of the programme of the directory `programme`. */
  constructor(programme: string) {
    this.#programme = programme;
  }

  /**
   * Performs `check`, the run `name` of the verdicts without its prefix
   * `browser: `, and records whether it passed; returns whether it did.
   */
  async run(name: string, check: () => Promise<void>): Promise<boolean> {
    const run = `browser: ${name}`;
    if (run in this.#results) {
      throw new Error(`two runs are named ${name}, of which one would be lost`);
    }
    try {
      await check();
      this.#results[run] = "passed";
      return true;
    } catch (error) {
      const failed = seen(error);
      this.#results[run] = { failed };
      console.log(`${this.#programme}, run "${name}" failed: ${failed}`);
      return false;
    }
  }

  /**
   * Writes the results where the judgement reads them, beside those of the
   * earlier tests of the programme. The tests of one file run in turn, so
   * none writes at the same time.
   */
  write(): void {
    const file = join(
      process.env["PROVATIA_SIMULATION_RESULTS"] ?? "",
      `${this.#programme}.json`,
    );
    const earlier = existsSync(file)
      ? (JSON.parse(readFileSync(file, "utf8")) as object)
      : {};
    writeFileSync(
      file,
      JSON.stringify({ ...earlier, ...this.#results }, null, 2),
    );
  }
}
