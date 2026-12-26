/**
 * Waiting requests: many held open at once while nothing changes, and how
 * soon one is answered after a change.
 */
import { setTimeout as sleep } from "node:timers/promises";

import type { Waits } from "../k6/script-input.ts";
import type { Measurement } from "./check.ts";
import { query, type Service, usage } from "./environment.ts";
import { counted, met, runK6 } from "./k6.ts";

/**
 * How long a request waits, within the 55 s the services take. It is longer
 * than the 10 s an instance waits for a connection, so an instance that
 * held one for each request would also fail requests.
 */
export const WAIT_SECONDS = 50;

/** The connections that `service` holds to its database. */
async function connections(service: Service): Promise<number> {
  const [[count] = []] = await query(
    `SELECT count(*) FROM pg_stat_activity WHERE application_name = '${service}'`,
    service === "platform" ? "platform-postgres" : "postgres",
  );
  return Number(count);
}

/** The most connections that `service` holds, read until `signal` aborts. */
async function mostConnections(
  service: Service,
  signal: AbortSignal,
): Promise<number> {
  let most = 0;
  while (!signal.aborted) {
    most = Math.max(most, await connections(service));
    await sleep(1000);
  }
  return most;
}

/**
 * Holds `requests` open on `service`, and measures whether each lasts its
 * wait and the service holds no more connections to its database meanwhile
 * than before.
 */
export async function holdWaiting(
  of: string,
  service: Service,
  requests: Waits["requests"],
): Promise<Measurement> {
  const waits: Waits = { service, seconds: WAIT_SECONDS, requests };
  const before = await connections(service);
  const held = new AbortController();
  const [metrics, most] = await Promise.all([
    runK6("waiting-requests.ts", waits, WAIT_SECONDS + 60).finally(() => {
      held.abort();
    }),
    mostConnections(service, held.signal),
  ]);
  const { mebibytes } = await usage(service);
  return {
    of,
    measured: `${counted(requests.length, "requests")} ${met(metrics) ? "held" : "sent, of which one failed or returned early"}; ${String(before)} connections before and at most ${String(most)} with them; the instance had held at most ${mebibytes.toFixed(0)} MiB since it started`,
    met: met(metrics) && most <= before,
  };
}

/** How long a request waits before the change, so that it is open by then. */
const OPEN_MILLISECONDS = 500;

/**
 * The milliseconds from the answer to `change` to that to `wait`, a waiting
 * request that is open when the change is made; negative if it came first.
 */
export async function delay(
  wait: () => Promise<unknown>,
  change: () => Promise<unknown>,
): Promise<number> {
  const [answeredAt, changedAt] = await Promise.all([
    wait().then(() => performance.now()),
    sleep(OPEN_MILLISECONDS)
      .then(change)
      .then(() => performance.now()),
  ]);
  return answeredAt - changedAt;
}

/** The middle of `times`, the later of two; NaN of none. */
export function median(times: readonly number[]): number {
  return (
    times.toSorted((first, second) => first - second)[
      Math.floor(times.length / 2)
    ] ?? Number.NaN
  );
}

/**
 * What the times between changes and the answers that report them, in
 * milliseconds, come to, each to be within `bound`.
 */
export function answered(
  of: string,
  times: readonly number[],
  bound: number,
): Measurement {
  const slowest = times.length === 0 ? Number.NaN : Math.max(...times);
  return {
    of,
    measured: `${counted(times.length, "answers")}, median ${median(times).toFixed(1)} ms, slowest ${slowest.toFixed(1)} ms after the change`,
    met: slowest <= bound,
  };
}
