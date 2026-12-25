/**
 * `kernel/performance#Each budgeted operation`: each operation on its own on
 * `kernel-1` at its budgeted rate, with the CPU time that the instance and
 * its database use for one, which tells what an installation of another size
 * needs. That of a submission or a completion holds the requests that
 * `k6/load.ts` sends to prepare it, moves or starts. Then
 * `kernel/performance#Doubling instances`: saves at that rate on each of the
 * two instances, compared with those on one.
 */
import { BUDGETS, type Operation } from "../k6/budgets.ts";
import type { Instance } from "../k6/script-input.ts";
import type { Check, Measurement } from "../lib/check.ts";
import {
  DATABASE_CPUS,
  databaseCpuSeconds,
  usage,
} from "../lib/environment.ts";
import { type Drive, drive } from "../lib/k6.ts";
import { INSTANCES, prepareDelivery, TEST_ITEMS } from "../lib/kernel.ts";

/** The CPU seconds used since the environment started. */
interface Cpu {
  readonly kernel: number;
  readonly database: number;
}

async function cpuSeconds(): Promise<Cpu> {
  const [{ cpuSeconds: kernel }, database] = await Promise.all([
    usage("kernel-1"),
    databaseCpuSeconds(),
  ]);
  return { kernel, database };
}

/**
 * `drive` on a delivery of its own, so that no attempt that an earlier
 * operation moved on or completed is met again, with the CPU seconds used
 * from its start to its end.
 */
async function driveCounting(
  operation: Operation,
  seconds: number,
  instances: readonly Instance[],
): Promise<Drive & { readonly cpu: Cpu }> {
  const delivery = await prepareDelivery({ items: TEST_ITEMS });
  let before: Promise<Cpu> | undefined;
  const driven = await drive(operation, delivery, seconds, instances, () => {
    before = cpuSeconds();
  });
  if (before === undefined) {
    throw new Error(`no ${operation} was made`);
  }
  const [from, to] = [await before, await cpuSeconds()];
  return {
    ...driven,
    cpu: {
      kernel: to.kernel - from.kernel,
      database: to.database - from.database,
    },
  };
}

export const operations: Check = {
  environment: "kernel",
  async measure(short) {
    const seconds = short ? 5 : 300;
    const measurements: Measurement[] = [];
    let alone: { met: boolean; databaseCpus: number } | undefined;
    for (const operation of Object.keys(BUDGETS) as Operation[]) {
      const { met, measured, cpu } = await driveCounting(operation, seconds, [
        "kernel-1",
      ]);
      const made = BUDGETS[operation].rate * seconds;
      const each = (used: number) => ((used * 1000) / made).toFixed(2);
      measurements.push({
        of: `\`kernel/performance#Each budgeted operation\`, ${operation}`,
        measured: `${measured}; CPU time of one, with the requests that prepare it, ${each(cpu.kernel)} ms of the kernel and ${each(cpu.database)} ms of the database`,
        met,
      });
      if (operation === "save") {
        alone = { met, databaseCpus: cpu.database / seconds };
      }
    }
    const both = await driveCounting("save", seconds, INSTANCES);
    const databaseCpus = both.cpu.database / seconds;
    measurements.push({
      of: "`kernel/performance#Doubling instances`",
      measured: `${both.measured}; the database used ${alone?.databaseCpus.toFixed(2) ?? "?"} CPUs with one instance and ${databaseCpus.toFixed(2)} with two, of its ${String(DATABASE_CPUS)}`,
      met: alone?.met === true && both.met && databaseCpus < DATABASE_CPUS / 2,
    });
    return measurements;
  },
};
