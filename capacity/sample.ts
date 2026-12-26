/**
 * Prints, every ten seconds until it is stopped, the CPUs that each container
 * used and the share of the time in which its limit held it back.
 */
import { execFile } from "node:child_process";
import { readFileSync } from "node:fs";
import { setTimeout as sleep } from "node:timers/promises";
import { promisify } from "node:util";

const EVERY_MILLISECONDS = 10_000;

interface Seen {
  readonly at: number;
  readonly used: number;
  readonly throttled: number;
  readonly periods: number;
  readonly held: number;
}

const last = new Map<string, Seen>();

/** The counters of the container's control group, or none once it is gone. */
function read(id: string): Seen | undefined {
  try {
    const path = `/sys/fs/cgroup/system.slice/docker-${id}.scope/cpu.stat`;
    const text = readFileSync(path, "utf8");
    const field = (name: string) =>
      Number(new RegExp(`^${name} (\\d+)$`, "m").exec(text)?.[1] ?? 0);
    return {
      at: performance.now(),
      used: field("usage_usec") / 1e6,
      throttled: field("throttled_usec") / 1e6,
      periods: field("nr_periods"),
      held: field("nr_throttled"),
    };
  } catch {
    return undefined;
  }
}

for (;;) {
  const { stdout } = await promisify(execFile)("docker", [
    ...["ps", "--no-trunc", "--format", "{{.ID}} {{.Names}}"],
  ]);
  const parts: string[] = [];
  for (const line of stdout.split("\n").filter((text) => text !== "")) {
    const [id = "", name = ""] = line.split(" ");
    const now = read(id);
    const before = last.get(id);
    if (now === undefined) {
      continue;
    }
    last.set(id, now);
    if (before === undefined) {
      continue;
    }
    const cpus = (now.used - before.used) / ((now.at - before.at) / 1000);
    const periods = now.periods - before.periods;
    const held = periods === 0 ? 0 : (now.held - before.held) / periods;
    if (cpus >= 0.01) {
      const short = name.replace(/^provatia-performance-|-1$/g, "");
      parts.push(`${short} ${cpus.toFixed(2)} (${(held * 100).toFixed(0)}%)`);
    }
  }
  if (parts.length > 0) {
    const at = new Date().toISOString().slice(11, 19);
    console.log(`CPUS ${at} ${parts.join(", ")}`);
  }
  await sleep(EVERY_MILLISECONDS);
}
