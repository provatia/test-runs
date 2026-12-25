/**
 * Whether the computer is idle enough to measure time on: another program's
 * work makes a latency its own.
 */
import { execFileSync } from "node:child_process";
import { setTimeout as sleep } from "node:timers/promises";

import { docker } from "./environment.ts";

/** The CPUs that every program together may use. */
const MAX_BUSY_CPUS = 1;

/** How long their use is measured. */
const SAMPLE_SECONDS = 10;

/** A program, by its process, with the CPU seconds it has used. */
type Programs = ReadonlyMap<string, number>;

/** The programs that `ps` lists in `output`, a line of each `pid time comm`. */
export function programs(output: string): Programs {
  return new Map(
    output
      .trim()
      .split("\n")
      .map((line) => {
        const [, pid = "", time = "", name = ""] =
          /^\s*(\d+)\s+(\S+)\s+(.*)$/.exec(line) ?? [];
        // `[[days-]hours:]minutes:seconds`.
        const [clock = "", days = "0"] = time.split("-").reverse();
        const seconds = clock
          .split(":")
          .reduce((total, part) => total * 60 + Number(part), 0);
        return [
          `${name.split("/").at(-1) ?? ""} (${pid})`,
          Number(days) * 86_400 + seconds,
        ];
      }),
  );
}

/**
 * What used more than `MAX_BUSY_CPUS` for the `seconds` between two
 * readings, the five that used most; nothing when the programs used less.
 */
export function busy(
  before: Programs,
  after: Programs,
  seconds: number,
): string[] {
  const used = [...after]
    .map(([name, total]): [string, number] => [
      name,
      (total - (before.get(name) ?? 0)) / seconds,
    ])
    .toSorted(([, first], [, second]) => second - first);
  const all = used.reduce((total, [, cpus]) => total + cpus, 0);
  return all <= MAX_BUSY_CPUS
    ? []
    : used
        .slice(0, 5)
        .map(([name, cpus]) => `${name} uses ${cpus.toFixed(1)} CPUs`);
}

/** The programs that run now. */
function running(): Programs {
  return programs(
    execFileSync("ps", ["-Ao", "pid=,time=,comm="], {
      encoding: "utf8",
      timeout: 10_000,
    }),
  );
}

/**
 * Returns once the computer is idle and no container runs, within
 * `withinSeconds`; throws what keeps it busy when it is not. No environment
 * may run meanwhile.
 */
export async function untilIdle(withinSeconds: number): Promise<void> {
  const deadline = Date.now() + withinSeconds * 1000;
  for (;;) {
    const before = running();
    await sleep(SAMPLE_SECONDS * 1000);
    const containers = await docker(["ps", "--format", "{{.Names}}"]);
    const found = [
      ...containers
        .split("\n")
        .filter((name) => name !== "")
        .map((name) => `the container ${name} runs`),
      ...busy(before, running(), SAMPLE_SECONDS),
    ];
    if (found.length === 0) {
      return;
    }
    if (Date.now() >= deadline) {
      throw new Error(`the computer is busy: ${found.join("; ")}`);
    }
  }
}
