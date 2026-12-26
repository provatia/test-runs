/**
 * A test of a testing programme with its runs: each shows in a browser
 * whether the reference simulation meets a demand, and is recorded for
 * `verdicts.spec.ts`, which judges the verdicts by them.
 */
import { existsSync, globSync, readFileSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";
import { test as base, expect } from "@playwright/test";

const PROGRAMMES = new URL("../../../../programmes/", import.meta.url);

/**
 * What the verdicts say of each run that they name, by the directory of its
 * programme and its own name: a verdict of another programme gives both.
 */
const VERDICTS = new Map<string, Set<string>>();
for (const file of globSync("*/verdicts.json", { cwd: PROGRAMMES })) {
  const judged = JSON.parse(
    readFileSync(new URL(file, PROGRAMMES), "utf8"),
  ) as Record<
    string,
    { readonly verdict: string; readonly runs: readonly string[] }
  >;
  for (const { verdict, runs } of Object.values(judged)) {
    for (const run of runs) {
      const named = run.includes("/browser: ")
        ? run
        : `${file.split("/")[0] ?? ""}/${run}`;
      VERDICTS.set(named, (VERDICTS.get(named) ?? new Set()).add(verdict));
    }
  }
}

/** The results of runs, by their names: `passed`, or what a failed one saw. */
type Results = Record<string, "passed" | { readonly failed: string }>;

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

/** The runs of one test. */
export class Runs {
  readonly results: Results = {};
  readonly #programme: string;

  /** The runs of the programme of the directory `programme`. */
  constructor(programme: string) {
    this.#programme = programme;
  }

  /**
   * Performs `check`, the run `name` of the verdicts without its prefix
   * `browser: `. One that fails fails its test, which first goes on to the
   * others, unless a verdict `unmet` names it. One that no verdict names shows
   * nothing, and is refused.
   */
  async run(name: string, check: () => Promise<void>): Promise<void> {
    const run = `browser: ${name}`;
    const verdicts = VERDICTS.get(`${this.#programme}/${run}`);
    if (verdicts === undefined) {
      throw new Error(`no verdict names the run "${name}"`);
    }
    const failed = await check().then(() => undefined, seen);
    this.results[run] = failed === undefined ? "passed" : { failed };
    if (!verdicts.has("unmet")) {
      expect.soft(failed, `the run "${name}" failed`).toBeUndefined();
    }
  }
}

/**
 * Writes `results` where the judgement reads those of `programme`, beside
 * those of its earlier tests: the tests of one file run in turn.
 */
function write(programme: string, results: Results): void {
  const file = join(
    process.env["PROVATIA_SIMULATION_RESULTS"] ?? "",
    `${programme}.json`,
  );
  const earlier = existsSync(file)
    ? (JSON.parse(readFileSync(file, "utf8")) as Results)
    : {};
  writeFileSync(file, JSON.stringify({ ...earlier, ...results }, null, 2));
}

/** A test of the programme that its file is named after, with its runs. */
export const test = base.extend<{ runs: Runs }>({
  // Playwright reads from the pattern which fixtures this one needs.
  // eslint-disable-next-line no-empty-pattern
  runs: async ({}, use, { file }) => {
    const programme = basename(file, ".spec.ts");
    const runs = new Runs(programme);
    await use(runs);
    write(programme, runs.results);
  },
});
