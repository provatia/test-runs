/** Runs a script of `k6/` on the environment, and reads what it measured. */
import { spawn } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir, userInfo } from "node:os";
import { basename, dirname, join } from "node:path";
import { text } from "node:stream/consumers";

import { INPUT, type Load } from "../k6/script-input.ts";
import { COMPOSE } from "./environment.ts";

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
 * The metrics in the `summary` that `script` printed. A load of which every
 * request fails, or every one of its operation, asks what the services do
 * not take: it says nothing of them.
 */
export function metricsOf(script: string, summary: string): Metrics {
  if (summary === "") {
    throw new Error(`${script} ended without its summary`);
  }
  const metrics = JSON.parse(summary) as Metrics;
  for (const [name, { values }] of Object.entries(metrics)) {
    if (name.startsWith("http_req_failed") && values["rate"] === 1) {
      throw new Error(`every request of ${script} failed`);
    }
  }
  return metrics;
}

/** Runs `script` with `input` for `seconds` at most, and returns its metrics. */
export async function runK6(
  script: string,
  input: unknown,
  seconds: number,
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
        stdio: ["ignore", "pipe", "inherit"],
        timeout: (seconds + MARGIN_SECONDS) * 1000,
      },
    );
    return metricsOf(script, await text(k6.stdout));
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

/** Drives `load` for `seconds`. */
export async function drive(
  load: Omit<Load, "seconds">,
  seconds: number,
): Promise<Drive> {
  const metrics = await runK6("load.ts", { ...load, seconds }, seconds);
  return { met: met(metrics), measured: describe(metrics, load.operation) };
}
