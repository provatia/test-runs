/** Runs a script of `k6/` on the environment, and reads what it measured. */
import { spawn } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir, userInfo } from "node:os";
import { basename, dirname, join } from "node:path";
import { text } from "node:stream/consumers";
import { createInterface } from "node:readline";

import { BUDGETS, type Operation } from "../k6/budgets.ts";
import {
  INPUT,
  type Instance,
  type Load,
  SETUP_TIMEOUT_SECONDS,
  STARTED,
} from "../k6/script-input.ts";
import { COMPOSE } from "./environment.ts";
import type { Delivery } from "./kernel.ts";

/** A metric of k6's summary. */
interface Metric {
  readonly values: Readonly<Record<string, number>>;
  readonly thresholds?: Readonly<Record<string, { readonly ok: boolean }>>;
}

/** The metrics of a run, by name, each with the thresholds it is held to. */
export type Metrics = Readonly<Record<string, Metric>>;

/** The time k6 is given beside its load, to start and to report. */
const MARGIN_SECONDS = 120;

/**
 * Runs `script` with `input` for `seconds` at most, calls `onStarted` when
 * it says that its load has started, and returns its metrics.
 */
export async function runK6(
  script: string,
  input: unknown,
  seconds: number,
  onStarted?: () => void,
): Promise<Metrics> {
  // Nobody but its owner may open it, so k6 runs as that user.
  const directory = mkdtempSync(join(tmpdir(), "provatia-k6-"));
  const { uid, gid } = userInfo();
  try {
    writeFileSync(join(directory, basename(INPUT)), JSON.stringify(input));
    const k6 = spawn(
      "docker",
      [
        ...COMPOSE,
        ...["run", "--rm", "--no-TTY"],
        ...["--user", `${String(uid)}:${String(gid)}`],
        ...["--volume", `${directory}:${dirname(INPUT)}:ro`],
        ...["k6", "run", "--quiet", `/scripts/${script}`],
      ],
      {
        stdio: ["ignore", "pipe", "pipe"],
        timeout: (seconds + MARGIN_SECONDS) * 1000,
      },
    );
    createInterface({ input: k6.stderr }).on("line", (line) => {
      if (line.includes(STARTED)) {
        onStarted?.();
      } else {
        console.error(line);
      }
    });
    const summary = await text(k6.stdout);
    if (summary === "") {
      throw new Error(`${script} ended without its summary`);
    }
    return JSON.parse(summary) as Metrics;
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
}

/** Whether `metrics` are within every threshold of their script. */
export function met(metrics: Metrics): boolean {
  return Object.values(metrics).every(({ thresholds = {} }) =>
    Object.values(thresholds).every(({ ok }) => ok),
  );
}

/** The value `name` of `metric` in `metrics`, which its script always has. */
export function valueOf(metrics: Metrics, metric: string, name: string) {
  return metrics[metric]?.values[name] ?? Number.NaN;
}

/** `count` with a comma between thousands, and what is counted. */
export function counted(count: number, what: string): string {
  return `${count.toLocaleString("en-US")} ${what}`;
}

/** How the requests of `operation` went, in words. */
export function describe(metrics: Metrics, operation: string): string {
  const requests = `{operation:${operation}}`;
  const latency = (name: string) =>
    valueOf(metrics, `http_req_duration${requests}`, name).toFixed(2);
  return [
    counted(valueOf(metrics, `http_reqs${requests}`, "count"), "requests"),
    `${counted(valueOf(metrics, "dropped_iterations", "count"), "dropped")} and ${counted(valueOf(metrics, "http_req_failed", "passes"), "failed")}`,
    `median ${latency("med")} ms`,
    `99th percentile ${latency("p(99)")} ms`,
  ].join(", ");
}

/** What a load did. */
export interface Drive {
  /** Whether it was within the budget of its operation. */
  readonly met: boolean;
  readonly measured: string;
}

/**
 * Drives `operation` in `delivery` for `seconds` at its budgeted rate on
 * each of `instances`.
 */
export async function drive(
  operation: Operation,
  { credential, delivery, items }: Delivery,
  seconds: number,
  instances: readonly Instance[],
  onStarted?: () => void,
): Promise<Drive> {
  const load: Load = {
    operation,
    instances,
    rate: BUDGETS[operation].rate * instances.length,
    seconds,
    credential,
    delivery,
    items,
  };
  const metrics = await runK6(
    "load.ts",
    load,
    SETUP_TIMEOUT_SECONDS + seconds,
    onStarted,
  );
  return { met: met(metrics), measured: describe(metrics, operation) };
}
