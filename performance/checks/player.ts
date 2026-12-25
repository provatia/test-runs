/**
 * The budgets of `specs/player/performance`, which the player's own suite
 * measures in a browser slowed to the reference device, against `kernel-1`.
 */
import { spawn } from "node:child_process";
import { text } from "node:stream/consumers";

import type { Check } from "../lib/check.ts";
import { ADDRESSES } from "../lib/environment.ts";
import { prepareTenant } from "../lib/kernel.ts";

/** What Playwright's JSON reporter says of each test, as far as it is read. */
interface Report {
  readonly suites: readonly {
    readonly specs: readonly {
      readonly title: string;
      readonly tests: readonly {
        readonly results: readonly {
          readonly status: string;
          readonly stdout: readonly { readonly text?: string }[];
        }[];
      }[];
    }[];
  }[];
}

export const player: Check = {
  environment: "kernel",
  async measure(short) {
    const { credential } = await prepareTenant();
    const suite = spawn(
      "pnpm",
      [
        ...["--filter", "@provatia/player", "exec", "playwright", "test"],
        ...["--project", "budget", "--reporter", "json", "--workers", "1"],
        ...["--repeat-each", short ? "1" : "5"],
      ],
      {
        env: {
          ...process.env,
          PROVATIA_URL: ADDRESSES["kernel-1"],
          PROVATIA_CREDENTIAL: credential,
        },
        stdio: ["ignore", "pipe", "inherit"],
        timeout: 900_000,
      },
    );
    const { suites } = JSON.parse(await text(suite.stdout)) as Report;
    const runs = suites
      .flatMap(({ specs }) => specs)
      .map(({ title, tests }) => {
        const results = tests.flatMap((test) => test.results);
        return {
          title,
          printed: results.flatMap(({ stdout }) =>
            stdout.map((line) => (line.text ?? "").trim()),
          ),
          passed: results.every(({ status }) => status === "passed"),
          skipped: results.some(({ status }) => status === "skipped"),
        };
      });
    // A machine slower than the reference device skips each budget, and
    // records none.
    if (runs.some(({ skipped }) => skipped)) {
      throw new Error(
        `no budget was measured: ${runs.flatMap(({ printed }) => printed).join("; ")}`,
      );
    }
    if (runs.length === 0) {
      throw new Error("the player's suite measured no budget");
    }
    return [...Map.groupBy(runs, ({ title }) => title)].map(
      ([title, repeated]) => ({
        of: `Player: ${title}`,
        measured: repeated.flatMap(({ printed }) => printed).join("; "),
        met: repeated.every(({ passed }) => passed),
      }),
    );
  },
};
