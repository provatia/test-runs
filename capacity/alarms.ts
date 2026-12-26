/**
 * What an operator's alarms say as an instance, or its database, comes to its
 * limit, and what candidates have noticed by then: `node alarms.ts alarms`.
 */
import { execFile } from "node:child_process";
import { mkdirSync } from "node:fs";
import { promisify } from "node:util";

import { prepareDelivery } from "../performance/lib/kernel.ts";
import {
  addresses,
  limit,
  load,
  measured,
  print,
  rounded,
  say,
  sleep,
  startAttempts,
  up,
} from "./lib.ts";

const KERNEL = ["kernel-1", "kernel-2"];
const WATCHED = ["kernel-1", "kernel-2", "postgres"];
const COLLECTED = "/tmp/collected";

/** The alarm of `docs/operating.md`, "What to watch". */
const UTILIZATION = "provatia.db.client.connection.utilization";
const ALARM_ABOVE = 0.9;

interface Point {
  readonly timeUnixNano: string;
  readonly asDouble?: number;
}
interface Written {
  readonly resourceMetrics?: readonly {
    readonly scopeMetrics?: readonly {
      readonly metrics?: readonly {
        readonly name: string;
        readonly gauge?: { readonly dataPoints?: readonly Point[] };
      }[];
    }[];
  }[];
}

/** The values of the gauge between two moments, one a second. */
async function gauge(from: number, to: number): Promise<number[]> {
  const { stdout } = await promisify(execFile)(
    "sudo",
    ["cat", `${COLLECTED}/metrics.jsonl`],
    { maxBuffer: 2 ** 29 },
  );
  const found = new Map<number, number>();
  for (const line of stdout.split("\n").filter((text) => text !== "")) {
    const { resourceMetrics = [] } = JSON.parse(line) as Written;
    for (const { scopeMetrics = [] } of resourceMetrics) {
      for (const { metrics = [] } of scopeMetrics) {
        for (const { name, gauge: read } of metrics) {
          for (const point of read?.dataPoints ?? []) {
            const at = Number(BigInt(point.timeUnixNano) / 1_000_000n);
            if (name === UTILIZATION && at >= from && at <= to) {
              found.set(at, point.asDouble ?? 0);
            }
          }
        }
      }
    }
  }
  return [...found].sort(([one], [other]) => one - other).map(([, at]) => at);
}

/** The most samples in a row above the alarm's bound. */
function inARow(values: readonly number[]): number {
  let [most, now] = [0, 0];
  for (const value of values) {
    now = value > ALARM_ABOVE ? now + 1 : 0;
    most = Math.max(most, now);
  }
  return most;
}

async function alarms(): Promise<void> {
  mkdirSync(COLLECTED, { recursive: true });
  await up(KERNEL, {
    files: ["telemetry.yaml"],
    variables: { COLLECTED },
  });
  for (const service of WATCHED) {
    await limit(service, { cpus: 4, cpuset: "0-3" });
  }
  const delivery = await prepareDelivery({ items: 100 });
  const [first] = await addresses("kernel-1");
  const [second] = await addresses("kernel-2");
  const attempts = await startAttempts(delivery, 3000, [
    first ?? "",
    second ?? "",
  ]);
  const input = { mode: "saves", input: attempts, output: attempts };
  const step = async (
    name: Readonly<Record<string, unknown>>,
    kernel: string | undefined,
    rate: number,
    seconds: number,
  ) => {
    const from = Date.now();
    const { result, used } = await measured(WATCHED, () =>
      load({ ...input, kernel: [kernel], rate, seconds }, "3"),
    );
    // What is still in progress ends, and the last sample is written.
    const to = Date.now();
    await sleep(3000);
    const values = await gauge(from, to);
    print("alarm", {
      ...name,
      rate,
      saves: result.answers["save"],
      left_out: result.left_out,
      utilization: {
        samples: values.length,
        median: rounded(
          [...values].sort((one, other) => one - other)[
            Math.floor(values.length / 2)
          ] ?? 0,
          2,
        ),
        most: rounded(Math.max(0, ...values), 2),
        seconds_above_the_bound_in_a_row: inARow(values),
      },
      used,
    });
  };
  await limit("kernel-1", { cpus: 0.5, cpuset: "0" });
  await limit("kernel-2", { cpus: 0.5, cpuset: "0" });
  await limit("postgres", { cpus: 1.5, cpuset: "1-2" });
  // What telling the collector costs: one instance tells it, one does not.
  for (const round of [1, 2]) {
    await step({ of: "telemetry", round }, first, 300, 30);
    await step({ of: "no telemetry", round }, second, 300, 30);
  }
  for (const rate of [300, 400, 500, 600, 700, 800, 1000]) {
    await step({ of: "an instance of 0.5 CPUs" }, first, rate, 75);
  }
  await limit("kernel-1", { cpus: 1.5, cpuset: "0-1" });
  await limit("postgres", { cpus: 0.5, cpuset: "2" });
  for (const rate of [200, 300, 400, 500, 600, 800]) {
    await step({ of: "a database of 0.5 CPUs" }, first, rate, 75);
  }
}

await alarms();
say("alarms ended");
