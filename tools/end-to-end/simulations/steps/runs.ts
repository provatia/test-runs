/**
 * A test of a testing programme with its runs: each shows in a browser
 * whether the reference simulation meets a demand, and is judged by the
 * verdicts that name it.
 */
import { appendFileSync } from "node:fs";
import { basename, join } from "node:path";
import { test as base, expect } from "@playwright/test";

import { VERDICTS } from "./verdicts.ts";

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
  readonly performed: string[] = [];
  readonly #programme: string;

  /** The runs of the programme of the directory `programme`. */
  constructor(programme: string) {
    this.#programme = programme;
  }

  /**
   * Performs `check`, the run `name` of the verdicts without its prefix
   * `browser: `. One that does not bear out its verdicts fails its test, which
   * first goes on to the others.
   */
  async run(name: string, check: () => Promise<void>): Promise<void> {
    this.performed.push(name);
    const failed = await check().then(() => undefined, seen);
    expect.soft(VERDICTS.problems(this.#programme, name, failed)).toEqual([]);
  }
}

/**
 * A test of the programme that its file is named after, with its runs, whose
 * names it leaves to the setup, which looks for those that none performed.
 */
export const test = base.extend<{ runs: Runs }>({
  // Playwright reads from the pattern which fixtures this one needs.
  // eslint-disable-next-line no-empty-pattern
  runs: async ({}, use, { file }) => {
    const programme = basename(file, ".spec.ts");
    const runs = new Runs(programme);
    await use(runs);
    appendFileSync(
      join(process.env["PROVATIA_SIMULATION_RUNS"] ?? "", programme),
      runs.performed.map((name) => `${name}\n`).join(""),
    );
  },
});
